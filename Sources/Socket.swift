import Foundation

let home = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".thirdhand")
let socketPath = home.appendingPathComponent("thirdhand.sock").path

func socketAddress() -> sockaddr_un {
    var a = sockaddr_un()
    a.sun_family = sa_family_t(AF_UNIX)
    withUnsafeMutableBytes(of: &a.sun_path) { b in for (i, c) in socketPath.utf8.prefix(b.count - 1).enumerated() { b[i] = c } }
    return a
}

func connectSocket() -> Int32? {
    let fd = socket(AF_UNIX, SOCK_STREAM, 0)
    var a = socketAddress()
    let r = withUnsafePointer(to: &a) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) } }
    if r == 0 { return fd }
    close(fd)
    return nil
}

@discardableResult
func writeAll(_ fd: Int32, _ d: Data) -> Bool {
    d.withUnsafeBytes { p in
        var at = 0
        while at < d.count {
            let n = write(fd, p.baseAddress! + at, d.count - at)
            if n < 0, errno == EINTR { continue }
            if n <= 0 { return false }
            at += n
        }
        return true
    }
}

/// Copy everything from one descriptor to the other until it closes.
func pump(_ from: Int32, _ to: Int32) {
    var buf = [UInt8](repeating: 0, count: 65536)
    while true {
        let n = read(from, &buf, buf.count)
        if n < 0, errno == EINTR { continue }
        if n <= 0 || !writeAll(to, Data(buf[0..<n])) { return }
    }
}

/// Call `each` with every newline-ended line.
func lines(_ fd: Int32, _ each: (Data) -> Void) {
    var held = Data(), buf = [UInt8](repeating: 0, count: 65536)
    while true {
        let n = read(fd, &buf, buf.count)
        if n < 0, errno == EINTR { continue }
        if n <= 0 { return }
        held.append(buf, count: n)
        while let end = held.firstIndex(of: 10) {
            let line = Data(held[held.startIndex..<end])
            held = Data(held[held.index(after: end)...])
            if !line.isEmpty { each(line) }
        }
        if held.count > 4_000_000 { return }
    }
}
