//! 단일 직렬 저장 워커(`B-04` · `V1-NEW-02`).
//!
//! `JsonFileStore`(또는 테스트용 `SettingsStore`)를 전용 스레드 하나로 옮겨
//! `Ink::lock()` 안에서 디스크 쓰기/`sync_all`/`rename`이 절대 실행되지 않게 한다.

use crate::JsonFileStore;
use ink_app::{Loaded, SettingsStore, StoreAck, StoreError, StoreLocation};
use serde_json::Value;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle, ThreadId};

enum Task {
    Load(mpsc::SyncSender<Loaded>),
    Save {
        section: String,
        data: Value,
        ack: Option<StoreAck>,
    },
    Flush(mpsc::SyncSender<()>),
}

#[derive(Default)]
struct QueueInner {
    tasks: VecDeque<Task>,
    shutting_down: bool,
}

struct WorkerShared {
    queue: Mutex<QueueInner>,
    cv: Condvar,
    read_only: AtomicBool,
    location: Mutex<StoreLocation>,
    worker_thread_id: Mutex<Option<ThreadId>>,
    join: Mutex<Option<JoinHandle<()>>>,
}

/// Tauri managed state 등으로 공유해 종료 시 `flush_and_join()`을 호출할 수 있는 핸들.
#[derive(Clone)]
pub struct StoreHandle {
    shared: Arc<WorkerShared>,
}

impl StoreHandle {
    /// 현재까지 큐에 쌓인 쓰기 작업이 디스크에 반영될 때까지 대기한다.
    pub fn flush(&self) {
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
            if q.shutting_down {
                return;
            }
            q.tasks.push_back(Task::Flush(tx));
            self.shared.cv.notify_one();
        }
        let _ = rx.recv();
    }

    /// 대기 중인 모든 쓰기를 마친 뒤 워커 스레드를 안전하게 종료·합류한다(멱등).
    pub fn flush_and_join(&self) {
        {
            let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
            q.shutting_down = true;
            self.shared.cv.notify_all();
        }
        let is_worker = self
            .shared
            .worker_thread_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|tid| tid == thread::current().id());
        if is_worker {
            return;
        }
        let handle = self
            .shared
            .join
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

/// 모든 섹션(`settings`, `history`, `window`, 업데이트 기록)을 단일 스레드로 직렬화하는 `SettingsStore`.
pub struct StoreWorker {
    shared: Arc<WorkerShared>,
    handle: StoreHandle,
}

impl StoreWorker {
    /// 임의의 `SettingsStore`를 감싸 단일 직렬 워커 스레드를 시작한다.
    pub fn new(mut inner: Box<dyn SettingsStore>) -> (Self, StoreHandle) {
        let initial_loc = inner.location();
        let read_only = initial_loc.read_only;
        let shared = Arc::new(WorkerShared {
            queue: Mutex::new(QueueInner::default()),
            cv: Condvar::new(),
            read_only: AtomicBool::new(read_only),
            location: Mutex::new(initial_loc),
            worker_thread_id: Mutex::new(None),
            join: Mutex::new(None),
        });
        let worker_shared = Arc::clone(&shared);
        let handle_thread = thread::Builder::new()
            .name("shookshok-store-worker".into())
            .spawn(move || {
                *worker_shared
                    .worker_thread_id
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(thread::current().id());
                loop {
                    let next = {
                        let mut q = worker_shared.queue.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if let Some(task) = q.tasks.pop_front() {
                                break Some(task);
                            }
                            if q.shutting_down {
                                break None;
                            }
                            q = worker_shared.cv.wait(q).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    let Some(task) = next else {
                        break;
                    };
                    match task {
                        Task::Load(tx) => {
                            let loaded = inner.load();
                            let loc = inner.location();
                            worker_shared.read_only.store(loc.read_only, Ordering::Release);
                            *worker_shared.location.lock().unwrap_or_else(|e| e.into_inner()) = loc;
                            let _ = tx.send(loaded);
                        }
                        Task::Save { section, data, ack } => {
                            let res = inner.save_section(&section, &data);
                            if let Some(cb) = ack {
                                cb(res);
                            } else if let Err(e) = res {
                                log::warn!("store worker async save({section}) failed: {e}");
                            }
                        }
                        Task::Flush(tx) => {
                            let _ = tx.send(());
                        }
                    }
                }
            })
            .expect("spawn shookshok-store-worker");

        *shared.join.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle_thread);
        let handle = StoreHandle {
            shared: Arc::clone(&shared),
        };
        let worker = Self {
            shared,
            handle: handle.clone(),
        };
        (worker, handle)
    }

    /// 디스크 `JsonFileStore`를 여는 편의 생성자.
    pub fn open_json(dir: impl Into<PathBuf>, portable: bool) -> (Self, StoreHandle) {
        Self::new(Box::new(JsonFileStore::new(dir, portable)))
    }

    pub fn handle(&self) -> StoreHandle {
        self.handle.clone()
    }

    fn enqueue_save(&self, section: &str, data: Value, ack: Option<StoreAck>) {
        if self.shared.read_only.load(Ordering::Acquire) {
            if let Some(cb) = ack {
                cb(Err(StoreError::Io("read-only".into())));
            }
            return;
        }
        let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.shutting_down {
            if let Some(cb) = ack {
                cb(Err(StoreError::Io("store worker shut down".into())));
            }
            return;
        }
        if ack.is_none() {
            // fire-and-forget 요청은 같은 섹션의 선행 fire-and-forget 항목을 최신 스냅숏으로 병합한다.
            for existing in q.tasks.iter_mut().rev() {
                if let Task::Save {
                    section: s,
                    data: d,
                    ack: None,
                } = existing
                {
                    if s == section {
                        *d = data;
                        return;
                    }
                }
            }
        } else {
            // ack가 필요한 요청 앞의 동일 섹션 fire-and-forget 항목은 더 최신 스냅숏으로 대체된다.
            q.tasks.retain(|existing| {
                !matches!(
                    existing,
                    Task::Save { section: s, ack: None, .. } if s == section
                )
            });
        }
        q.tasks.push_back(Task::Save {
            section: section.to_string(),
            data,
            ack,
        });
        self.shared.cv.notify_one();
    }
}

impl Drop for StoreWorker {
    fn drop(&mut self) {
        self.handle.flush_and_join();
    }
}

impl SettingsStore for StoreWorker {
    fn load(&mut self) -> Loaded {
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
            if q.shutting_down {
                return Loaded::default();
            }
            q.tasks.push_back(Task::Load(tx));
            self.shared.cv.notify_one();
        }
        rx.recv().unwrap_or_default()
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        if self.shared.read_only.load(Ordering::Acquire) {
            return Err(StoreError::Io("read-only".into()));
        }
        self.enqueue_save(name, data.clone(), None);
        Ok(())
    }

    fn save_section_async(&mut self, name: &str, data: Value, ack: Option<StoreAck>) {
        self.enqueue_save(name, data, ack);
    }

    fn is_async_worker(&self) -> bool {
        true
    }

    fn flush_and_join(&mut self) {
        self.handle.flush_and_join();
    }

    fn location(&self) -> StoreLocation {
        self.shared
            .location
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    struct ScriptedStore {
        dir: PathBuf,
        writes: Arc<AtomicUsize>,
        delay: Duration,
        fail_match: Option<i64>,
        sections: Mutex<Vec<(String, Value)>>,
    }

    impl SettingsStore for ScriptedStore {
        fn load(&mut self) -> Loaded {
            Loaded::default()
        }

        fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
            if !self.delay.is_zero() {
                thread::sleep(self.delay);
            }
            self.writes.fetch_add(1, Ordering::SeqCst);
            if let Some(fail_val) = self.fail_match {
                if data.pointer("/values/v").and_then(Value::as_i64) == Some(fail_val) {
                    return Err(StoreError::Io("injected failure".into()));
                }
            }
            self.sections
                .lock()
                .unwrap()
                .push((name.to_string(), data.clone()));
            Ok(())
        }

        fn location(&self) -> StoreLocation {
            StoreLocation {
                path: self.dir.to_string_lossy().into_owned(),
                portable: false,
                read_only: false,
            }
        }
    }

    #[test]
    fn 동일_섹션_fire_and_forget은_최신_스냅숏으로_병합되고_종료_flush로_유실이_없다() {
        let writes = Arc::new(AtomicUsize::new(0));
        let (mut worker, handle) = StoreWorker::new(Box::new(ScriptedStore {
            dir: PathBuf::from("mem"),
            writes: Arc::clone(&writes),
            delay: Duration::from_millis(30),
            fail_match: None,
            sections: Mutex::new(Vec::new()),
        }));
        let _ = worker.load();

        for i in 0..10 {
            worker.save_section_async("window", json!({ "n": i }), None);
        }
        let (tx, rx) = mpsc::sync_channel(1);
        worker.save_section_async(
            "settings",
            json!({ "values": { "v": 42 } }),
            Some(Box::new(move |r| {
                let _ = tx.send(r);
            })),
        );
        assert!(rx.recv().unwrap().is_ok());
        handle.flush_and_join();

        // 10회의 window fire-and-forget은 병합되어 최대 2회 이내로 줄어야 한다(첫 1건 실행 중 + 병합 1건).
        assert!(writes.load(Ordering::SeqCst) <= 3);
    }

    #[test]
    fn ack_콜백이_실패를_정확히_전달한다() {
        let (mut worker, handle) = StoreWorker::new(Box::new(ScriptedStore {
            dir: PathBuf::from("mem"),
            writes: Arc::new(AtomicUsize::new(0)),
            delay: Duration::ZERO,
            fail_match: Some(7),
            sections: Mutex::new(Vec::new()),
        }));
        let (tx1, rx1) = mpsc::sync_channel(1);
        let (tx2, rx2) = mpsc::sync_channel(1);
        worker.save_section_async("settings", json!({ "values": { "v": 7 } }), Some(Box::new(move |r| { let _ = tx1.send(r); })));
        worker.save_section_async("settings", json!({ "values": { "v": 8 } }), Some(Box::new(move |r| { let _ = tx2.send(r); })));
        assert!(rx1.recv().unwrap().is_err());
        assert!(rx2.recv().unwrap().is_ok());
        handle.flush_and_join();
    }
}
