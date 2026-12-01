// 맥 자동 입력 시험 도구(손쉬운 사용 권한 필요) — 단계를 차례로 보낸다. 좌표는 CG 전역 포인트.
// 사용법:
//   swift bench/mac/input.swift "move 960 540" "key opt+1" "wait 0.6" "drag 800 400 1100 500" "key esc"
//   swift bench/mac/input.swift "rdrag 400 300 700 500 20" "mdrag cmd+shift 200 200 500 400" "path 8 100,100 140,120 200,160"
//
// 기본 단계:
//   move x y                       커서 이동
//   click x y / rclick x y         좌/우 클릭
//   dclick x y                     좌 더블클릭
//   drag x0 y0 x1 y1 [걸음]        좌클릭 끌기 (기본 24걸음)
//   down x y / to x y [걸음] / up  좌클릭 누름 · 누른 채 이동 · 뗌
//   circle cx cy r                 좌클릭 누른 채 원형 이동 (놓지 않음)
//   scroll 칸                      스크롤 (+ = 위, 커서 자리)
//   key [cmd+|opt+|shift+|ctrl+]키 키 조합 입력 (⌘/⌥/⇧/⌃ 기호도 허용)
//   type 글자                      유니코드 문자열 입력
//   wait 초                        대기
//
// 보강 단계(하위 명령):
//   rdown x y / rto x y [걸음] / rup        우클릭 누름 · 우클릭 누른 채 이동 · 우클릭 뗌
//   rdrag x0 y0 x1 y1 [걸음]                우클릭 끌기 (기본 24걸음)
//   moddown <수식키> / modup                수식키(cmd+shift 등) 누르기 유지 / 모두 떼기
//   mclick <수식키> x y                     수식키 누른 채 좌클릭
//   mrclick <수식키> x y                    수식키 누른 채 우클릭
//   mdrag <수식키> x0 y0 x1 y1 [걸음]       수식키 누른 채 좌클릭 끌기
//   mrdrag <수식키> x0 y0 x1 y1 [걸음]      수식키 누른 채 우클릭 끌기
//   path <간격ms> <x0,y0> <x1,y1> ...       지정 ms 간격으로 점 목록 따라 좌클릭 끌기(판서 획 재현용)
//   rpath <간격ms> <x0,y0> <x1,y1> ...      지정 ms 간격으로 점 목록 따라 우클릭 끌기
//   mpath <수식키> <간격ms> <x0,y0> ...     수식키 누른 채 지정 ms 간격 점 목록 따라 좌클릭 끌기
//
// 키 이름: a~z · 0~9 · esc · enter · space · tab · delete · f1~f4 · up · down · left · right
// 수식키: cmd(⌘) · opt(⌥) · shift(⇧) · ctrl(⌃), '+'로 연결
// osascript System Events는 자동화 권한 창이 따로 떠서 쓰지 않는다(인수인계 2026-11-25 §4).
import CoreGraphics
import Foundation

let src = CGEventSource(stateID: .hidSystemState)
let named: [String: CGKeyCode] = [
  "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13,
  "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "9": 25, "7": 26,
  "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46,
  "enter": 36, "tab": 48, "space": 49, "delete": 51, "esc": 53,
  "f1": 122, "f2": 120, "f3": 99, "f4": 118, "left": 123, "right": 124, "down": 125, "up": 126,
]
let mods: [String: (CGEventFlags, CGKeyCode)] = [
  "cmd": (.maskCommand, 55), "⌘": (.maskCommand, 55),
  "shift": (.maskShift, 56), "⇧": (.maskShift, 56),
  "opt": (.maskAlternate, 58), "⌥": (.maskAlternate, 58),
  "ctrl": (.maskControl, 59), "⌃": (.maskControl, 59),
]
var cursor = CGEvent(source: nil)?.location ?? .zero
var heldModFlags: CGEventFlags = []
var heldModKeys: [(CGEventFlags, CGKeyCode)] = []

func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap) }

func parseModList(_ spec: String) -> [(CGEventFlags, CGKeyCode)] {
  let parts = spec.lowercased().split(separator: "+").map(String.init).filter { !$0.isEmpty }
  return parts.map { m in
    guard let pair = mods[m] else { fatalError("모르는 보조 키: \(m)") }
    return pair
  }
}

func pushMods(_ spec: String) -> [(CGEventFlags, CGKeyCode)] {
  let list = parseModList(spec)
  for (f, k) in list {
    heldModFlags.insert(f)
    heldModKeys.append((f, k))
    let e = CGEvent(keyboardEventSource: src, virtualKey: k, keyDown: true)
    e?.flags = heldModFlags
    post(e)
    usleep(15_000)
  }
  return list
}

func popMods(_ count: Int) {
  guard count > 0 else { return }
  let slice = heldModKeys.suffix(count)
  heldModKeys.removeLast(min(count, heldModKeys.count))
  for (f, k) in slice.reversed() {
    heldModFlags.remove(f)
    let e = CGEvent(keyboardEventSource: src, virtualKey: k, keyDown: false)
    e?.flags = heldModFlags
    post(e)
    usleep(15_000)
  }
}

func releaseAllMods() {
  popMods(heldModKeys.count)
}

func mouse(_ t: CGEventType, _ p: CGPoint, _ b: CGMouseButton = .left) {
  cursor = p
  let e = CGEvent(mouseEventSource: src, mouseType: t, mouseCursorPosition: p, mouseButton: b)
  if !heldModFlags.isEmpty {
    e?.flags = (e?.flags ?? []).union(heldModFlags)
  }
  post(e)
}

func dragMouse(_ button: CGMouseButton, _ a: CGPoint, _ b: CGPoint, _ steps: Int) {
  let downType: CGEventType = button == .right ? .rightMouseDown : .leftMouseDown
  let dragType: CGEventType = button == .right ? .rightMouseDragged : .leftMouseDragged
  let upType: CGEventType = button == .right ? .rightMouseUp : .leftMouseUp
  let n = max(1, steps)
  mouse(.mouseMoved, a, button); usleep(60_000)
  mouse(downType, a, button); usleep(50_000)
  for i in 1...n {
    let t = Double(i) / Double(n)
    mouse(dragType, CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t), button)
    usleep(16_000)
  }
  usleep(40_000)
  mouse(upType, b, button)
  usleep(80_000)
}

func parsePoint(_ token: String) -> CGPoint {
  let xy = token.split(separator: ",").compactMap { Double($0) }
  guard xy.count == 2 else { fatalError("잘못된 좌표 형식(x,y 필요): \(token)") }
  return CGPoint(x: xy[0], y: xy[1])
}

func dragPath(_ button: CGMouseButton, _ intervalMs: Double, _ pts: [CGPoint]) {
  guard let first = pts.first else { fatalError("경로 점이 비어 있습니다") }
  let downType: CGEventType = button == .right ? .rightMouseDown : .leftMouseDown
  let dragType: CGEventType = button == .right ? .rightMouseDragged : .leftMouseDragged
  let upType: CGEventType = button == .right ? .rightMouseUp : .leftMouseUp
  let stepUs = useconds_t(max(0.0, intervalMs) * 1_000.0)
  mouse(.mouseMoved, first, button); usleep(60_000)
  mouse(downType, first, button)
  if stepUs > 0 { usleep(stepUs) }
  for p in pts.dropFirst() {
    mouse(dragType, p, button)
    if stepUs > 0 { usleep(stepUs) }
  }
  mouse(upType, pts.last ?? first, button)
  usleep(80_000)
}

func key(_ spec: String) {
  var parts = spec.lowercased().split(separator: "+").map(String.init)
  guard let name = parts.popLast(), let code = named[name] else { fatalError("모르는 키: \(spec)") }
  var flags: CGEventFlags = heldModFlags
  for m in parts {
    guard let (f, k) = mods[m] else { fatalError("모르는 보조 키: \(m)") }
    flags.insert(f)
    let e = CGEvent(keyboardEventSource: src, virtualKey: k, keyDown: true); e?.flags = flags; post(e); usleep(15_000)
  }
  for down in [true, false] {
    // 기본 플래그(F 키의 fn 표시 등)는 두고 보조 키만 더한다 — 빈 값으로 덮으면 F1 전역 단축키가 안 먹는다
    let e = CGEvent(keyboardEventSource: src, virtualKey: code, keyDown: down)
    if let e { e.flags = e.flags.union(flags) }
    post(e); usleep(20_000)
  }
  for m in parts.reversed() {
    let (f, k) = mods[m]!
    flags.remove(f)
    let e = CGEvent(keyboardEventSource: src, virtualKey: k, keyDown: false); e?.flags = flags; post(e); usleep(15_000)
  }
}

func type(_ text: String) {
  for ch in text {
    var u = Array(String(ch).utf16)
    for down in [true, false] {
      let e = CGEvent(keyboardEventSource: src, virtualKey: 0, keyDown: down)
      e?.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u); post(e); usleep(25_000)
    }
  }
}

for step in CommandLine.arguments.dropFirst() {
  let w = step.split(separator: " ").map(String.init)
  let n = w.dropFirst().compactMap { Double($0) }
  switch w.first {
  case "move": mouse(.mouseMoved, CGPoint(x: n[0], y: n[1])); usleep(60_000)
  case "key": key(w[1])
  case "type": type(w.dropFirst().joined(separator: " "))
  case "wait": usleep(useconds_t(n[0] * 1_000_000))
  case "click", "rclick":
    let p = CGPoint(x: n[0], y: n[1]), r = w[0] == "rclick"
    mouse(.mouseMoved, p, r ? .right : .left); usleep(60_000)
    mouse(r ? .rightMouseDown : .leftMouseDown, p, r ? .right : .left); usleep(60_000)
    mouse(r ? .rightMouseUp : .leftMouseUp, p, r ? .right : .left); usleep(60_000)
  case "drag", "rdrag":
    let btn: CGMouseButton = w[0] == "rdrag" ? .right : .left
    let steps = n.count > 4 ? Int(n[4]) : 24
    dragMouse(btn, CGPoint(x: n[0], y: n[1]), CGPoint(x: n[2], y: n[3]), steps)
  case "dclick":
    let p = CGPoint(x: n[0], y: n[1])
    mouse(.mouseMoved, p); usleep(60_000)
    for state in [1, 2] as [Int64] {
      for t in [CGEventType.leftMouseDown, .leftMouseUp] {
        let e = CGEvent(mouseEventSource: src, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
        e?.setIntegerValueField(.mouseEventClickState, value: state)
        if !heldModFlags.isEmpty { e?.flags = (e?.flags ?? []).union(heldModFlags) }
        post(e); usleep(30_000)
      }
    }
    usleep(60_000)
  case "down": mouse(.mouseMoved, CGPoint(x: n[0], y: n[1])); usleep(60_000); mouse(.leftMouseDown, cursor); usleep(50_000)
  case "rdown": mouse(.mouseMoved, CGPoint(x: n[0], y: n[1]), .right); usleep(60_000); mouse(.rightMouseDown, cursor, .right); usleep(50_000)
  case "to", "rto":
    let btn: CGMouseButton = w[0] == "rto" ? .right : .left
    let dragType: CGEventType = btn == .right ? .rightMouseDragged : .leftMouseDragged
    let (a, b) = (cursor, CGPoint(x: n[0], y: n[1]))
    let steps = max(1, n.count > 2 ? Int(n[2]) : 12)
    for i in 1...steps {
      let t = Double(i) / Double(steps)
      mouse(dragType, CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t), btn); usleep(16_000)
    }
  case "up": mouse(.leftMouseUp, cursor); usleep(80_000)
  case "rup": mouse(.rightMouseUp, cursor, .right); usleep(80_000)
  case "circle":
    for i in 0...48 {
      let t = Double(i) / 48 * 2 * Double.pi
      mouse(.leftMouseDragged, CGPoint(x: n[0] + n[2] * cos(t), y: n[1] + n[2] * sin(t))); usleep(16_000)
    }
  case "scroll":
    let e = CGEvent(scrollWheelEvent2Source: src, units: .line, wheelCount: 1, wheel1: Int32(n[0]), wheel2: 0, wheel3: 0)
    if !heldModFlags.isEmpty { e?.flags = (e?.flags ?? []).union(heldModFlags) }
    post(e); usleep(80_000)
  case "moddown":
    _ = pushMods(w[1])
  case "modup":
    releaseAllMods()
  case "mclick", "mrclick":
    let r = w[0] == "mrclick", btn: CGMouseButton = r ? .right : .left
    let nums = w.dropFirst(2).compactMap { Double($0) }
    let p = CGPoint(x: nums[0], y: nums[1])
    let pushed = pushMods(w[1])
    mouse(.mouseMoved, p, btn); usleep(60_000)
    mouse(r ? .rightMouseDown : .leftMouseDown, p, btn); usleep(60_000)
    mouse(r ? .rightMouseUp : .leftMouseUp, p, btn); usleep(60_000)
    popMods(pushed.count)
  case "mdrag", "mrdrag":
    let btn: CGMouseButton = w[0] == "mrdrag" ? .right : .left
    let nums = w.dropFirst(2).compactMap { Double($0) }
    let steps = nums.count > 4 ? Int(nums[4]) : 24
    let pushed = pushMods(w[1])
    dragMouse(btn, CGPoint(x: nums[0], y: nums[1]), CGPoint(x: nums[2], y: nums[3]), steps)
    popMods(pushed.count)
  case "path", "rpath":
    let btn: CGMouseButton = w[0] == "rpath" ? .right : .left
    let intervalMs = Double(w[1]) ?? 8.0
    let pts = w.dropFirst(2).map(parsePoint)
    dragPath(btn, intervalMs, pts)
  case "mpath":
    let pushed = pushMods(w[1])
    let intervalMs = Double(w[2]) ?? 8.0
    let pts = w.dropFirst(3).map(parsePoint)
    dragPath(.left, intervalMs, pts)
    popMods(pushed.count)
  default: fatalError("모르는 단계: \(step)")
  }
}

releaseAllMods()
