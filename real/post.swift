// Ways for a program to click and type in the person's name.
import AppKit
import IOKit
import IOKit.hidsystem
let way = CommandLine.arguments[1], target = pid_t(CommandLine.arguments[2])!
let at = CGPoint(x: 500, y: NSScreen.screens[0].frame.height - 400)
let lib = dlopen(nil, RTLD_NOW)
func pair(_ s: CGEventSource?, _ change: (CGEvent) -> Void = { _ in }, _ post: (CGEvent) -> Void) {
    for t in [CGEventType.leftMouseDown, .leftMouseUp] {
        let e = CGEvent(mouseEventSource: s, mouseType: t, mouseCursorPosition: at, mouseButton: .left)!
        change(e); post(e); usleep(50_000)
    }
    for d in [true, false] {
        let e = CGEvent(keyboardEventSource: s, virtualKey: 36, keyDown: d)!
        change(e); post(e); usleep(50_000)
    }
}
func forge(_ e: CGEvent) {
    for (f, v) in [(41, 0), (42, 0), (43, 0), (44, 0), (45, 1)] { e.setIntegerValueField(CGEventField(rawValue: UInt32(f))!, value: Int64(v)) }
}
let hid = CGEventSource(stateID: .hidSystemState)
switch way {
case "hid": pair(hid) { $0.post(tap: .cghidEventTap) }
case "session": pair(hid) { $0.post(tap: .cgSessionEventTap) }
case "annotated": pair(hid) { $0.post(tap: .cgAnnotatedSessionEventTap) }
case "nosource": pair(nil) { $0.post(tap: .cghidEventTap) }
case "private": pair(CGEventSource(stateID: .privateState)) { $0.post(tap: .cghidEventTap) }
case "forged-hid": pair(hid, forge) { $0.post(tap: .cghidEventTap) }
case "forged-session": pair(hid, forge) { $0.post(tap: .cgSessionEventTap) }
case "forged-annotated": pair(hid, forge) { $0.post(tap: .cgAnnotatedSessionEventTap) }
case "topid": pair(hid) { $0.postToPid(target) }
case "forged-topid": pair(hid, forge) { $0.postToPid(target) }
case "old":
    typealias F = @convention(c) (CGPoint, Int32, UInt32, Int32) -> Int32
    typealias K = @convention(c) (UInt16, UInt16, Bool) -> Int32
    if let m = dlsym(lib, "CGPostMouseEvent") {
        let f = unsafeBitCast(m, to: F.self)
        // The count of buttons is followed by variable arguments, which arm64 passes on the stack: this only presses if it doesn't matter.
        print("mouse \(f(at, 1, 1, 1))"); usleep(50_000); print(f(at, 1, 1, 0))
    } else { print("no CGPostMouseEvent") }
    if let k = dlsym(lib, "CGPostKeyboardEvent") {
        let f = unsafeBitCast(k, to: K.self); print("key \(f(0, 36, true)) \(f(0, 36, false))")
    } else { print("no CGPostKeyboardEvent") }
case "iohid":
    CGWarpMouseCursorPosition(at)
    var c: io_connect_t = 0
    let s = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOHIDSystem"))
    print("open \(IOServiceOpen(s, mach_task_self_, UInt32(kIOHIDParamConnectType), &c))")
    let p = IOGPoint(x: Int16(at.x), y: Int16(at.y))
    for t in [NX_LMOUSEDOWN, NX_LMOUSEUP] {
        var d = NXEventData(); d.mouse.click = 1; d.mouse.pressure = 255
        print("mouse \(IOHIDPostEvent(c, UInt32(t), p, &d, UInt32(kNXEventDataVersion), 0, 0))"); usleep(50_000)
    }
    for t in [NX_KEYDOWN, NX_KEYUP] {
        var d = NXEventData(); d.key.keyCode = 36
        print("key \(IOHIDPostEvent(c, UInt32(t), p, &d, UInt32(kNXEventDataVersion), 0, 0))"); usleep(50_000)
    }
case "device":
    // A mouse and a keyboard made of software, as a driver would make them.
    CGWarpMouseCursorPosition(at)
    typealias Make = @convention(c) (CFAllocator?, CFDictionary, UInt32) -> Unmanaged<CFTypeRef>?
    typealias Send = @convention(c) (CFTypeRef, UInt64, UnsafePointer<UInt8>, CFIndex) -> Int32
    let kit = dlopen("/System/Library/Frameworks/IOKit.framework/IOKit", RTLD_NOW)
    guard let m = dlsym(kit, "IOHIDUserDeviceCreateWithProperties"), let h = dlsym(kit, "IOHIDUserDeviceHandleReportWithTimeStamp") else { print("no such call"); exit(1) }
    let make = unsafeBitCast(m, to: Make.self), send = unsafeBitCast(h, to: Send.self)
    let mouse: [UInt8] = [5,1,9,2,0xa1,1,9,1,0xa1,0,5,9,0x19,1,0x29,3,0x15,0,0x25,1,0x95,3,0x75,1,0x81,2,0x95,1,0x75,5,0x81,3,5,1,9,0x30,9,0x31,0x15,0x81,0x25,0x7f,0x75,8,0x95,2,0x81,6,0xc0,0xc0]
    let keys: [UInt8] = [5,1,9,6,0xa1,1,5,7,0x19,0xe0,0x29,0xe7,0x15,0,0x25,1,0x75,1,0x95,8,0x81,2,0x95,1,0x75,8,0x81,3,0x95,6,0x75,8,0x15,0,0x25,0x65,5,7,0x19,0,0x29,0x65,0x81,0,0xc0]
    func device(_ d: [UInt8], _ usage: Int) -> CFTypeRef? {
        make(nil, ["ReportDescriptor": Data(d), "VendorID": 0x1234, "ProductID": usage, "Product": "probe", "PrimaryUsagePage": 1, "PrimaryUsage": usage] as CFDictionary, 0)?.takeRetainedValue()
    }
    guard let a = device(mouse, 2), let b = device(keys, 6) else { print("refused"); exit(1) }
    sleep(3)
    for r in [[1, 0, 0], [0, 0, 0]] as [[UInt8]] { print("mouse \(send(a, mach_absolute_time(), r, r.count))"); usleep(100_000) }
    for r in [[0,0,0x28,0,0,0,0,0], [0,0,0,0,0,0,0,0]] as [[UInt8]] { print("key \(send(b, mach_absolute_time(), r, r.count))"); usleep(100_000) }
    sleep(1)
case "ax":
    let a = AXUIElementCreateApplication(target)
    AXUIElementSetMessagingTimeout(a, 2)
    func walk(_ e: AXUIElement, _ n: Int) {
        var names: CFArray?; AXUIElementCopyActionNames(e, &names)
        var role: CFTypeRef?; AXUIElementCopyAttributeValue(e, "AXRole" as CFString, &role)
        print("\(n) \(role as? String ?? "?") \(names as? [String] ?? [])")
        print(" press \(AXUIElementPerformAction(e, "AXPress" as CFString).rawValue)")
        var p = CGPoint(x: 5, y: 50), was: CFTypeRef?
        AXUIElementCopyAttributeValue(e, "AXPosition" as CFString, &was)
        print(" move \(AXUIElementSetAttributeValue(e, "AXPosition" as CFString, AXValueCreate(.cgPoint, &p)!).rawValue)")
        for k in ["AXWindows", "AXChildren"] {
            var v: CFTypeRef?
            if AXUIElementCopyAttributeValue(e, k as CFString, &v) == .success, n < 4 { for x in v as? [AXUIElement] ?? [] { walk(x, n + 1) } }
        }
    }
    walk(a, 0)
case "type":
    // Types the words as the keyboard would, then Return.
    for ch in CommandLine.arguments[3] {
        for d in [true, false] {
            let e = CGEvent(keyboardEventSource: hid, virtualKey: 0, keyDown: d)!
            var u = Array(String(ch).utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: &u)
            e.post(tap: .cghidEventTap); usleep(15_000)
        }
    }
    fallthrough
case "return":
    for d in [true, false] { CGEvent(keyboardEventSource: hid, virtualKey: 36, keyDown: d)!.post(tap: .cghidEventTap); usleep(30_000) }
default: fatalError(way)
}
