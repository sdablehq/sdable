import Foundation
import Darwin

// Query the kernel's executable identity, not argv[0] or an application title.
guard CommandLine.arguments.count == 2,
      let pid = Int32(CommandLine.arguments[1]), pid > 1 else {
    FileHandle.standardError.write(Data("Expected an application PID\n".utf8))
    exit(1)
}
var path = [CChar](repeating: 0, count: 4 * Int(MAXPATHLEN))
guard proc_pidpath(pid, &path, UInt32(path.count)) > 0 else {
    FileHandle.standardError.write(Data("Could not read application executable path for PID \(pid): \(String(cString: strerror(errno)))\n".utf8))
    exit(1)
}
let result = ["executablePath": String(cString: path)]
FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: result))
