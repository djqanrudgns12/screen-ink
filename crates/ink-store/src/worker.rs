//! 단일 직렬 저장 워커.
//!
//! `JsonFileStore`(또는 테스트용 `SettingsStore`)를 전용 스레드 하나로 옮겨
//! `Ink::lock()` 안에서 디스크 쓰기/`sync_all`/`rename`이 절대 실행되지 않게 한다.

use crate::JsonFileStore;
use ink_app::{Loaded, PersistHook, SaveRequest, SettingsStore, StoreAck, StoreError, StoreLocation};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

/// 실패한 섹션 쓰기를 다시 시도하는 간격(연속 실패마다 다음 칸, 마지막 칸에서 멈춤).
const RETRY_BACKOFF_MS: [u64; 7] = [250, 500, 1_000, 2_000, 4_000, 8_000, 15_000];
/// 시작 때 I/O 오류로 읽기 전용이 된 저장소를 백그라운드에서 다시 읽어 보는 간격(실패할수록 물러서고 마지막 칸에서 멈춤).
const RECOVER_BACKOFF_SECS: [u64; 5] = [3, 6, 12, 24, 60];

/// `attempt`번째(0부터) 다시 읽기 전 기다릴 시간.
pub(crate) fn recover_delay(attempt: usize) -> Duration {
    Duration::from_secs(RECOVER_BACKOFF_SECS[attempt.min(RECOVER_BACKOFF_SECS.len() - 1)])
}
/// `flush()`가 줄에 쌓인 쓰기를 기다리는 최대 시간(창을 만들기 전 기록처럼 디스크에 먼저 있어야 하는 쓰기용).
const FLUSH_WAIT: Duration = Duration::from_millis(500);

enum Task {
    Load(mpsc::SyncSender<Loaded>),
    /// 섹션 하나의 최신 스냅숏. 아직 시작하지 않은 같은 섹션 쓰기는 하나로 합쳐지고 완료 콜백은 모두 모인다.
    Save {
        section: String,
        data: Value,
        acks: Vec<StoreAck>,
        /// 디스크에 반영되면 부를 후크(합쳐진 요청 것 모두)
        persisted: Vec<PersistHook>,
        /// 실패하면 다시 쓸지 — 합쳐진 요청 가운데 하나라도 '호출자가 되돌리지 않는' 쓰기면 다시 쓴다.
        retry: bool,
    },
    Flush(mpsc::SyncSender<()>),
}

/// 쓰기에 실패해 아직 디스크에 없는 구역 스냅숏과, 반영되면 부를 후크.
struct Dirty {
    data: Value,
    persisted: Vec<PersistHook>,
}

#[derive(Default)]
struct QueueInner {
    tasks: VecDeque<Task>,
    shutting_down: bool,
    /// 쓰기에 실패해 아직 디스크에 없는 섹션별 최신 스냅숏. 같은 섹션의 더 새 쓰기가 성공하거나,
    /// 실패하면 다시 쓰는 더 새 쓰기가 오면 그 쓰기가 대신한다.
    dirty: BTreeMap<String, Dirty>,
    retry_at: Option<Instant>,
    retry_step: usize,
    /// 시작 읽기가 I/O 오류였던 저장소를 다시 읽어 볼 시각
    recover_at: Option<Instant>,
    /// 다시 읽기에 성공해 서비스가 가져가기를 기다리는 파일
    recovered: Option<Loaded>,
    /// 지금까지 실패한 다시 읽기 횟수(물러서기 칸)
    recover_step: usize,
}

impl QueueInner {
    /// 실패한 스냅숏을 기억한다. 실패하면 다시 쓰는 더 새 쓰기가 이미 줄에 있으면 그것이 대신한다(후크는 그 쓰기로 넘긴다).
    /// 줄에 있는 쓰기가 '호출자가 되돌리는' 쓰기뿐이면 그 쓰기가 실패할 수 있으므로 이 스냅숏을 남겨 둔다.
    fn mark_dirty(&mut self, section: String, data: Value, mut persisted: Vec<PersistHook>) {
        for task in self.tasks.iter_mut() {
            if let Task::Save { section: s, persisted: p, retry: true, .. } = task {
                if *s == section {
                    p.append(&mut persisted);
                    return;
                }
            }
        }
        match self.dirty.get_mut(&section) {
            Some(d) => {
                d.data = data;
                d.persisted.append(&mut persisted);
            }
            None => {
                self.dirty.insert(section, Dirty { data, persisted });
            }
        }
    }

    fn schedule_retry_after_failure(&mut self) {
        let ms = RETRY_BACKOFF_MS[self.retry_step.min(RETRY_BACKOFF_MS.len() - 1)];
        self.retry_step = self.retry_step.saturating_add(1);
        self.retry_at = Some(Instant::now() + Duration::from_millis(ms));
    }

    /// 쓰기가 한 번 성공하면 디스크가 살아난 것으로 보고 밀린 섹션을 바로 다시 쓴다.
    fn note_success(&mut self) {
        self.retry_step = 0;
        if !self.dirty.is_empty() {
            self.retry_at = Some(Instant::now());
        }
    }
}

struct WorkerShared {
    queue: Mutex<QueueInner>,
    cv: Condvar,
    read_only: AtomicBool,
    /// 시작 읽기 I/O 오류로 읽기 전용이 되었고 아직 회복하지 못함
    recovering: AtomicBool,
    location: Mutex<StoreLocation>,
    /// 다시 읽기에 성공하면 부르는 깨우기(서비스 틱을 돌린다)
    recovered_waker: Mutex<Option<RecoveredWaker>>,
    worker_thread_id: Mutex<Option<ThreadId>>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl WorkerShared {
    fn lock_queue(&self) -> MutexGuard<'_, QueueInner> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 워커 스레드가 패닉으로 끝나도 줄에 남은 완료 콜백·flush 대기자가 영원히 기다리지 않게 정리한다.
struct PanicGuard(Arc<WorkerShared>);

impl Drop for PanicGuard {
    fn drop(&mut self) {
        if !thread::panicking() {
            return;
        }
        let drained: Vec<Task> = {
            let mut q = self.0.lock_queue();
            q.shutting_down = true;
            q.dirty.clear();
            q.tasks.drain(..).collect()
        };
        self.0.cv.notify_all();
        for task in drained {
            if let Task::Save { acks, .. } = task {
                for cb in acks {
                    cb(Err(StoreError::Io("store worker panicked".into())));
                }
            }
            // Load·Flush 송신자는 여기서 버려져 기다리던 쪽이 바로 깨어난다.
        }
    }
}

type RecoveredWaker = Box<dyn Fn() + Send + Sync>;

/// Tauri managed state 등으로 공유해 종료 시 `flush_and_join()`을 호출할 수 있는 핸들.
#[derive(Clone)]
pub struct StoreHandle {
    shared: Arc<WorkerShared>,
}

impl StoreHandle {
    /// 현재까지 큐에 쌓인 쓰기 작업을 디스크에 반영(실패해 밀린 섹션은 한 번 더 시도)할 때까지 대기한다.
    pub fn flush(&self) {
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut q = self.shared.lock_queue();
            if q.shutting_down {
                return;
            }
            q.tasks.push_back(Task::Flush(tx));
            self.shared.cv.notify_one();
        }
        let _ = rx.recv();
    }

    /// `flush`와 같지만 최대 `timeout`만 기다린다. 시간 안에 끝났으면 `true`(워커 스레드 자신이 부르면 기다리지 않고 `false`).
    pub fn flush_timeout(&self, timeout: Duration) -> bool {
        if self.on_worker_thread() {
            return false;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut q = self.shared.lock_queue();
            if q.shutting_down {
                return false;
            }
            q.tasks.push_back(Task::Flush(tx));
            self.shared.cv.notify_one();
        }
        rx.recv_timeout(timeout).is_ok()
    }

    /// `flush_and_join`을 따로 도는 스레드에서 하고 최대 `limit`만 기다린다. 시간 안에 끝났으면 `true`.
    /// 느린 저장 장치(네트워크 드라이브·USB)에서 종료가 멈추지 않게 한다 — 넘으면 워커는 마저 쓰다 프로세스와 함께 끝난다.
    pub fn flush_and_join_timeout(&self, limit: Duration) -> bool {
        let (tx, rx) = mpsc::sync_channel(1);
        let handle = self.clone();
        let spawned = thread::Builder::new().name("shookshok-store-join".into()).spawn(move || {
            handle.flush_and_join();
            let _ = tx.send(());
        });
        match spawned {
            Ok(_) => rx.recv_timeout(limit).is_ok(),
            Err(_) => {
                self.flush_and_join();
                true
            }
        }
    }

    /// 밀린 쓰기까지 디스크에 반영될 때까지 최대 `FLUSH_WAIT` 기다린다. 다 반영됐으면 `true`.
    /// 서비스 잠금 밖에서 부른다(설정 폴더 열기·업데이트 전 백업·종료 직전).
    pub fn flush_bounded(&self) -> bool {
        self.flush_timeout(FLUSH_WAIT) && !self.has_unsaved()
    }

    fn on_worker_thread(&self) -> bool {
        self.shared
            .worker_thread_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|tid| tid == thread::current().id())
    }

    /// 대기 중인 모든 쓰기를 마친 뒤(밀린 섹션은 마지막으로 한 번 더 시도) 워커 스레드를 종료·합류한다(멱등).
    pub fn flush_and_join(&self) {
        {
            let mut q = self.shared.lock_queue();
            q.shutting_down = true;
            self.shared.cv.notify_all();
        }
        if self.on_worker_thread() {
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

    /// 다시 읽기에 성공했을 때 부를 깨우기를 단다(서비스가 주기 틱 없이 회복을 알게).
    pub fn set_recovered_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        *self.shared.recovered_waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(waker));
    }

    /// 아직 디스크에 반영하지 못한(실패 뒤 재시도 대기) 섹션이 있는지.
    pub fn has_unsaved(&self) -> bool {
        !self.shared.lock_queue().dirty.is_empty()
    }
}

enum Work {
    Task(Task),
    /// 실패해 밀린 섹션 다시 쓰기(`true` = 종료 전 마지막 시도)
    Retry(BTreeMap<String, Dirty>, bool),
    Recover,
    Exit,
}

fn next_work(shared: &WorkerShared) -> Work {
    let mut q = shared.lock_queue();
    loop {
        if let Some(task) = q.tasks.pop_front() {
            return Work::Task(task);
        }
        let now = Instant::now();
        if !q.dirty.is_empty() {
            let due = q.retry_at.unwrap_or(now);
            if q.shutting_down || due <= now {
                let final_try = q.shutting_down;
                return Work::Retry(std::mem::take(&mut q.dirty), final_try);
            }
        }
        if q.shutting_down {
            return Work::Exit;
        }
        if q.recover_at.is_some_and(|t| t <= now) {
            q.recover_at = None;
            return Work::Recover;
        }
        let wake = [
            (!q.dirty.is_empty()).then(|| q.retry_at.unwrap_or(now)),
            q.recover_at,
        ]
        .into_iter()
        .flatten()
        .min();
        q = match wake {
            Some(t) => {
                shared
                    .cv
                    .wait_timeout(q, t.saturating_duration_since(now))
                    .unwrap_or_else(|e| e.into_inner())
                    .0
            }
            None => shared.cv.wait(q).unwrap_or_else(|e| e.into_inner()),
        };
    }
}

fn sync_location(shared: &WorkerShared, inner: &dyn SettingsStore) {
    let loc = inner.location();
    shared.read_only.store(loc.read_only, Ordering::Release);
    *shared.location.lock().unwrap_or_else(|e| e.into_inner()) = loc;
}

/// 밀린 구역을 다시 쓸 순서 — 설정 구역을 맨 먼저(설정 구역이 없는 파일에는 다른 구역을 쓸 수 없다).
fn settings_first(mut dirty: BTreeMap<String, Dirty>) -> Vec<(String, Dirty)> {
    let mut order = Vec::with_capacity(dirty.len());
    if let Some(settings) = dirty.remove("settings") {
        order.push(("settings".to_string(), settings));
    }
    order.extend(dirty);
    order
}

/// 밀린 섹션을 다시 쓴다. 성공하면 반영 후크를 부르고, 실패하면(마지막 시도가 아니면) 다시 밀어 두고 다음 시도를 미룬다.
fn retry_dirty(shared: &WorkerShared, inner: &mut dyn SettingsStore, dirty: BTreeMap<String, Dirty>, final_try: bool) {
    for (section, d) in settings_first(dirty) {
        match inner.save_section(&section, &d.data) {
            Ok(()) => {
                shared.lock_queue().note_success();
                for hook in d.persisted {
                    hook();
                }
            }
            Err(e) if final_try => {
                log::warn!("store worker final retry({section}) failed, giving up: {e}");
            }
            Err(e) => {
                log::warn!("store worker retry({section}) failed: {e}");
                let mut q = shared.lock_queue();
                q.mark_dirty(section, d.data, d.persisted);
                q.schedule_retry_after_failure();
            }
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
            recovering: AtomicBool::new(false),
            location: Mutex::new(initial_loc),
            recovered_waker: Mutex::new(None),
            worker_thread_id: Mutex::new(None),
            join: Mutex::new(None),
        });
        let worker_shared = Arc::clone(&shared);
        let handle_thread = thread::Builder::new()
            .name("shookshok-store-worker".into())
            .spawn(move || {
                let _guard = PanicGuard(Arc::clone(&worker_shared));
                *worker_shared
                    .worker_thread_id
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(thread::current().id());
                loop {
                    match next_work(&worker_shared) {
                        Work::Exit => break,
                        Work::Task(Task::Load(tx)) => {
                            let loaded = inner.load();
                            sync_location(&worker_shared, inner.as_ref());
                            let recovering = inner.recovering();
                            worker_shared.recovering.store(recovering, Ordering::Release);
                            if recovering {
                                let mut q = worker_shared.lock_queue();
                                q.recover_step = 0;
                                q.recover_at = Some(Instant::now() + recover_delay(0));
                            }
                            let _ = tx.send(loaded);
                        }
                        Work::Task(Task::Save { section, data, acks, persisted, retry }) => {
                            let res = inner.save_section(&section, &data);
                            let mut done_hooks = Vec::new();
                            {
                                let mut q = worker_shared.lock_queue();
                                match &res {
                                    Ok(()) => {
                                        // 이 쓰기가 같은 구역의 밀린 옛 스냅숏을 대신했다 — 그 후크도 반영된 것으로 본다.
                                        if let Some(old) = q.dirty.remove(&section) {
                                            done_hooks.extend(old.persisted);
                                        }
                                        q.note_success();
                                        done_hooks.extend(persisted);
                                    }
                                    Err(e) => {
                                        log::warn!("store worker save({section}) failed: {e}");
                                        if retry {
                                            q.mark_dirty(section, data, persisted);
                                            q.schedule_retry_after_failure();
                                        }
                                        // 되돌리는 쪽만 있는 쓰기는 다시 쓰지 않는다 — 호출자가 되돌린 뒤 지금 값으로 다시 저장한다.
                                    }
                                }
                            }
                            for hook in done_hooks {
                                hook();
                            }
                            for cb in acks {
                                cb(res.clone());
                            }
                        }
                        Work::Task(Task::Flush(tx)) => {
                            let dirty = std::mem::take(&mut worker_shared.lock_queue().dirty);
                            if !dirty.is_empty() {
                                retry_dirty(&worker_shared, inner.as_mut(), dirty, false);
                            }
                            let _ = tx.send(());
                        }
                        Work::Retry(dirty, final_try) => {
                            retry_dirty(&worker_shared, inner.as_mut(), dirty, final_try);
                        }
                        Work::Recover => {
                            if let Some(loaded) = inner.retry_load() {
                                sync_location(&worker_shared, inner.as_ref());
                                // 파일을 먼저 내려놓고 회복 표시를 끈다 — 서비스가 둘 사이를 보고 놓치지 않게.
                                worker_shared.lock_queue().recovered = Some(loaded);
                                worker_shared.recovering.store(false, Ordering::Release);
                                if let Some(wake) = worker_shared.recovered_waker.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                                    wake();
                                }
                            } else if inner.recovering() {
                                let mut q = worker_shared.lock_queue();
                                q.recover_step = q.recover_step.saturating_add(1);
                                q.recover_at = Some(Instant::now() + recover_delay(q.recover_step));
                            } else {
                                worker_shared.recovering.store(false, Ordering::Release);
                            }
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

    fn enqueue_save(&self, section: &str, data: Value, req: SaveRequest) -> Result<(), StoreError> {
        let SaveRequest { ack, on_persisted, caller_rolls_back } = req;
        let reject = |ack: Option<StoreAck>, why: &str| -> Result<(), StoreError> {
            let err = StoreError::Io(why.into());
            if let Some(cb) = ack {
                cb(Err(err.clone()));
            }
            Err(err)
        };
        if self.shared.read_only.load(Ordering::Acquire) {
            return reject(ack, "read-only");
        }
        let mut q = self.shared.lock_queue();
        if q.shutting_down {
            drop(q);
            return reject(ack, "store worker shut down");
        }
        let retry = !caller_rolls_back;
        let mut persisted: Vec<PersistHook> = on_persisted.into_iter().collect();
        // 실패하면 다시 쓰는 더 새 스냅숏이 오면, 실패해 밀린 같은 섹션 스냅숏은 필요 없다(그 후크는 새 쓰기로 넘긴다).
        if retry {
            if let Some(mut old) = q.dirty.remove(section) {
                old.persisted.append(&mut persisted);
                persisted = old.persisted;
            }
        }
        // 아직 시작하지 않은 같은 섹션 쓰기는 최신 스냅숏 하나로 합치고 완료 콜백·후크는 모두 모은다.
        // 섹션마다 대기 중인 쓰기는 많아야 하나라 내용이 지워지는 일 없이 순서도 유지된다.
        for existing in q.tasks.iter_mut() {
            if let Task::Save { section: s, data: d, acks, persisted: p, retry: r } = existing {
                if s == section {
                    *d = data;
                    acks.extend(ack);
                    p.append(&mut persisted);
                    *r |= retry;
                    return Ok(());
                }
            }
        }
        q.tasks.push_back(Task::Save {
            section: section.to_string(),
            data,
            acks: ack.into_iter().collect(),
            persisted,
            retry,
        });
        self.shared.cv.notify_one();
        Ok(())
    }
}

impl Drop for StoreWorker {
    fn drop(&mut self) {
        self.handle.flush_and_join();
    }
}

impl StoreWorker {
    /// 워커가 읽기를 끝내지 못했다(종료 중·패닉). 파일이 없다는 뜻이 아니므로 처음 설치로 보지 않고
    /// 읽기 전용으로 시작한다 — 기존 사용자에게 시작 마법사를 띄우거나 처음 값으로 덮어쓰지 않게.
    fn load_unavailable(&self) -> Loaded {
        log::warn!("store worker could not load settings; starting read-only");
        self.shared.read_only.store(true, Ordering::Release);
        self.shared.location.lock().unwrap_or_else(|e| e.into_inner()).read_only = true;
        Loaded::unavailable()
    }
}

impl SettingsStore for StoreWorker {
    fn load(&mut self) -> Loaded {
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut q = self.shared.lock_queue();
            if q.shutting_down {
                drop(q);
                return self.load_unavailable();
            }
            q.tasks.push_back(Task::Load(tx));
            self.shared.cv.notify_one();
        }
        match rx.recv() {
            Ok(loaded) => loaded,
            Err(_) => self.load_unavailable(),
        }
    }

    /// 줄에 쌓인 쓰기가 디스크에 반영될 때까지 최대 `FLUSH_WAIT` 기다린다. 시간이 넘었거나 실패해 밀린 섹션이
    /// 남았으면 오류로 알린다(그래도 워커는 그 섹션을 계속 다시 쓴다).
    fn flush(&mut self) -> Result<(), StoreError> {
        if !self.handle.flush_timeout(FLUSH_WAIT) {
            return Err(StoreError::Io("store flush timed out".into()));
        }
        if self.handle.has_unsaved() {
            return Err(StoreError::Io("store write pending retry".into()));
        }
        Ok(())
    }

    /// 워커 줄에 넣고 바로 돌아온다(`Ok` = 접수). 디스크 쓰기가 실패하면 워커가 그 섹션을 밀린 것으로 남겨
    /// 물러서며 다시 쓰고, 다음 쓰기·flush·종료 때도 한 번 더 시도한다.
    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        self.enqueue_save(name, data.clone(), SaveRequest::default())
    }

    fn save_section_with(&mut self, name: &str, data: Value, req: SaveRequest) {
        let _ = self.enqueue_save(name, data, req);
    }

    fn is_async_worker(&self) -> bool {
        true
    }

    fn flush_and_join(&mut self) {
        self.handle.flush_and_join();
    }

    fn recovering(&self) -> bool {
        self.shared.recovering.load(Ordering::Acquire)
    }

    fn take_recovered(&mut self) -> Option<Loaded> {
        self.shared.lock_queue().recovered.take()
    }

    fn has_recovered(&self) -> bool {
        self.shared.lock_queue().recovered.is_some()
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

    #[derive(Clone, Default)]
    struct Probe {
        writes: Arc<AtomicUsize>,
        fail_next: Arc<Mutex<usize>>,
        log: Arc<Mutex<Vec<(String, Value)>>>,
        paused: Arc<(Mutex<bool>, Condvar)>,
    }

    impl Probe {
        fn pause(&self, on: bool) {
            *self.paused.0.lock().unwrap() = on;
            self.paused.1.notify_all();
        }

        fn written(&self, section: &str) -> Vec<Value> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|(s, _)| s == section)
                .map(|(_, v)| v.clone())
                .collect()
        }
    }

    struct ScriptedStore {
        probe: Probe,
        delay: Duration,
        fail_match: Option<i64>,
    }

    /// 설정 구역이 써지기 전에는 다른 구역을 거절하는 저장소(파일 저장소의 규칙과 같다). 첫 설정 쓰기는 실패한다.
    struct SettingsFirstStore {
        probe: Probe,
        settings_written: bool,
        fail_first_settings: bool,
    }

    impl SettingsStore for SettingsFirstStore {
        fn load(&mut self) -> Loaded {
            Loaded::default()
        }

        fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
            if name == "settings" {
                if std::mem::take(&mut self.fail_first_settings) {
                    return Err(StoreError::Io("injected failure".into()));
                }
                self.settings_written = true;
            } else if !self.settings_written {
                return Err(StoreError::Io("settings section not written yet".into()));
            }
            self.probe.log.lock().unwrap().push((name.to_string(), data.clone()));
            Ok(())
        }

        fn location(&self) -> StoreLocation {
            StoreLocation { path: "mem".into(), portable: false, read_only: false }
        }
    }

    impl ScriptedStore {
        fn boxed(probe: &Probe, delay: Duration, fail_match: Option<i64>) -> Box<Self> {
            Box::new(Self { probe: probe.clone(), delay, fail_match })
        }
    }

    impl SettingsStore for ScriptedStore {
        fn load(&mut self) -> Loaded {
            Loaded::default()
        }

        fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
            {
                let (m, cv) = &*self.probe.paused;
                let mut g = m.lock().unwrap();
                while *g {
                    g = cv.wait(g).unwrap();
                }
            }
            if !self.delay.is_zero() {
                thread::sleep(self.delay);
            }
            self.probe.writes.fetch_add(1, Ordering::SeqCst);
            if name == "boom" {
                panic!("injected worker panic");
            }
            {
                let mut left = self.probe.fail_next.lock().unwrap();
                if *left > 0 {
                    *left -= 1;
                    return Err(StoreError::Io("injected failure".into()));
                }
            }
            if let Some(fail_val) = self.fail_match {
                if data.pointer("/values/v").and_then(Value::as_i64) == Some(fail_val) {
                    return Err(StoreError::Io("injected failure".into()));
                }
            }
            self.probe.log.lock().unwrap().push((name.to_string(), data.clone()));
            Ok(())
        }

        fn location(&self) -> StoreLocation {
            StoreLocation {
                path: "mem".into(),
                portable: false,
                read_only: false,
            }
        }
    }

    fn ack_channel() -> (StoreAck, mpsc::Receiver<Result<(), StoreError>>) {
        let (tx, rx) = mpsc::sync_channel(1);
        (
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
            rx,
        )
    }

    #[test]
    fn 회복_재읽기는_물러선다() {
        let delays: Vec<u64> = (0..6).map(|n| recover_delay(n).as_secs()).collect();
        assert_eq!(delays, vec![3, 6, 12, 24, 60, 60]);
        // 잠긴 채 10분이 지나도 다시 읽기는 15회 이하
        let (mut elapsed, mut reads) = (0u64, 0usize);
        loop {
            elapsed += recover_delay(reads).as_secs();
            if elapsed > 600 {
                break;
            }
            reads += 1;
        }
        assert!(reads <= 15, "10분 동안 다시 읽기 {reads}회");
    }

    #[test]
    fn 동일_섹션_fire_and_forget은_최신_스냅숏으로_병합되고_종료_flush로_유실이_없다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::from_millis(30), None));
        let _ = worker.load();

        for i in 0..10 {
            worker.save_section_async("window", json!({ "n": i }), None);
        }
        let (ack, rx) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 42 } }), Some(ack));
        assert!(rx.recv().unwrap().is_ok());
        handle.flush_and_join();

        // 10회의 window fire-and-forget은 병합되어 최대 2회 이내로 줄어야 한다(첫 1건 실행 중 + 병합 1건).
        assert!(probe.writes.load(Ordering::SeqCst) <= 3);
        assert_eq!(probe.written("window").last(), Some(&json!({ "n": 9 })));
    }

    #[test]
    fn 실패한_스냅숏의_완료_콜백은_실패를_받고_다음_쓰기는_성공을_받는다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, Some(7)));
        let (ack1, rx1) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 7 } }), Some(ack1));
        assert!(rx1.recv().unwrap().is_err());
        let (ack2, rx2) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 8 } }), Some(ack2));
        assert!(rx2.recv().unwrap().is_ok());
        handle.flush_and_join();
        assert_eq!(probe.written("settings"), vec![json!({ "values": { "v": 8 } })]);
    }

    #[test]
    fn 시작하지_않은_같은_섹션_ack_쓰기는_최신_스냅숏_한_번으로_합쳐진다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        probe.pause(true);
        worker.save_section_async("window", json!({ "n": 1 }), None);
        // window 쓰기가 멈춰 있는 동안 settings ack 쓰기 셋 + 비대기 하나
        let mut rxs = Vec::new();
        for v in 1..=3 {
            let (ack, rx) = ack_channel();
            worker.save_section_async("settings", json!({ "values": { "v": v } }), Some(ack));
            rxs.push(rx);
        }
        worker.save_section_async("settings", json!({ "values": { "v": 4 } }), None);
        probe.pause(false);
        for rx in rxs {
            assert!(rx.recv().unwrap().is_ok());
        }
        handle.flush_and_join();
        assert_eq!(probe.written("settings"), vec![json!({ "values": { "v": 4 } })], "가장 새 스냅숏 한 번만");
    }

    #[test]
    fn 실패한_쓰기는_밀린_섹션으로_남아_flush에서_다시_쓴다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        *probe.fail_next.lock().unwrap() = 1;
        assert!(worker.save_section("history", &json!({ "h": 1 })).is_ok());
        handle.flush();
        assert_eq!(probe.written("history"), vec![json!({ "h": 1 })], "flush가 밀린 섹션을 다시 쓴다");
        assert!(!handle.has_unsaved());

        // ack 쓰기와 합쳐진 비대기 내용도 ack 실패 뒤 다시 쓴다
        probe.pause(true);
        worker.save_section_async("window", json!({ "n": 1 }), None);
        worker.save_section_async("settings", json!({ "values": { "v": 5 } }), None);
        let (ack, rx) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 6 } }), Some(ack));
        // 멈춰 있던 window와 합쳐진 settings(v=5 비대기 + v=6 ack) 쓰기를 모두 한 번씩 실패시킨다
        *probe.fail_next.lock().unwrap() = 2;
        probe.pause(false);
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().is_err());
        assert!(handle.has_unsaved());
        handle.flush_and_join();
        assert_eq!(probe.written("window"), vec![json!({ "n": 1 })]);
        assert_eq!(probe.written("settings").last(), Some(&json!({ "values": { "v": 6 } })), "종료 전 마지막 시도로 다시 쓴다");
    }

    #[test]
    fn 밀린_섹션은_물러서며_저절로_다시_쓴다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        *probe.fail_next.lock().unwrap() = 2;
        let (ack, rx) = ack_channel();
        worker.save_section_async("window", json!({ "n": 1 }), Some(ack));
        assert!(rx.recv().unwrap().is_err(), "첫 시도 실패는 그대로 알린다");
        let deadline = Instant::now() + Duration::from_secs(5);
        while probe.written("window").is_empty() {
            assert!(Instant::now() < deadline, "물러서기 재시도가 일어나지 않음");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(probe.written("window"), vec![json!({ "n": 1 })]);
        assert!(probe.writes.load(Ordering::SeqCst) >= 3);
        handle.flush_and_join();
    }

    #[test]
    fn 더_새_스냅숏이_오면_밀린_옛_스냅숏은_버린다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        *probe.fail_next.lock().unwrap() = 1;
        let (ack, rx) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 1 } }), Some(ack));
        assert!(rx.recv().unwrap().is_err());
        worker.save_section_async("settings", json!({ "values": { "v": 2 } }), None);
        handle.flush_and_join();
        assert_eq!(probe.written("settings"), vec![json!({ "values": { "v": 2 } })]);
    }

    #[test]
    fn 워커가_패닉해도_대기_중_완료_콜백과_flush가_풀린다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        probe.pause(true);
        worker.save_section_async("boom", json!({}), None);
        let (ack, rx) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 1 } }), Some(ack));
        probe.pause(false);
        let res = rx.recv_timeout(Duration::from_secs(5)).expect("패닉 뒤에도 완료 콜백이 풀려야 한다");
        assert!(res.is_err());
        handle.flush();
        let (ack2, rx2) = ack_channel();
        worker.save_section_async("settings", json!({ "values": { "v": 2 } }), Some(ack2));
        assert!(rx2.recv_timeout(Duration::from_secs(1)).unwrap().is_err(), "죽은 워커는 새 쓰기를 바로 실패로 알린다");
        handle.flush_and_join();
    }

    #[test]
    fn 밀린_구역은_설정_구역부터_다시_쓴다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(Box::new(SettingsFirstStore {
            probe: probe.clone(),
            settings_written: false,
            fail_first_settings: true,
        }));
        worker.save_section_async("settings", json!({ "values": { "v": 1 } }), None);
        worker.save_section_async("history", json!({ "entries": [1] }), None);
        // 종료 전 마지막 시도는 한 번뿐이다 — 설정 구역을 먼저 써야 범위 기록도 써진다.
        handle.flush_and_join();
        assert_eq!(probe.written("settings"), vec![json!({ "values": { "v": 1 } })]);
        assert_eq!(probe.written("history"), vec![json!({ "entries": [1] })], "범위 기록을 잃지 않는다");
    }

    #[test]
    fn 닫힌_워커에_쓰면_오류를_돌려준다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::ZERO, None));
        handle.flush_and_join();
        assert!(worker.save_section("settings", &json!({})).is_err(), "버려지는 쓰기를 성공으로 알리지 않는다");
    }

    #[test]
    fn 느린_저장소에서도_종료_합류는_상한_안에_돌아온다() {
        let probe = Probe::default();
        let (mut worker, handle) = StoreWorker::new(ScriptedStore::boxed(&probe, Duration::from_millis(1_500), None));
        worker.save_section_async("settings", json!({ "values": { "v": 1 } }), None);
        let start = Instant::now();
        let done = handle.flush_and_join_timeout(Duration::from_millis(100));
        assert!(!done, "느린 쓰기를 다 기다리지 않는다");
        assert!(start.elapsed() < Duration::from_millis(1_000), "상한 안에 돌아온다: {:?}", start.elapsed());
        // 합류는 따로 도는 스레드가 맡는다 — 워커는 마저 쓰고 끝난다.
        let deadline = Instant::now() + Duration::from_secs(5);
        while probe.written("settings").is_empty() {
            assert!(Instant::now() < deadline, "남은 쓰기를 마치지 않음");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(probe.written("settings"), vec![json!({ "values": { "v": 1 } })]);
    }
}
