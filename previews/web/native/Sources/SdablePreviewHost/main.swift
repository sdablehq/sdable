import Containerization
import ContainerizationArchive
import ContainerizationExtras
import CryptoKit
import Foundation
import Network

private let protocolVersion = 1
private let runtimeVersion = "0.2.0"
private let initfsReference = "ghcr.io/apple/containerization/vminit:0.40.1"
private let kernelURL = URL(
    string: "https://github.com/kata-containers/kata-containers/releases/download/3.28.0/kata-static-3.28.0-arm64.tar.zst"
)!
private let kernelDigest = "f63d54507d1f18635d94475077e4c2330de4d8e05cedf25f7c38f063b0e66a91"
private let kernelPathInArchive = "opt/kata/share/kata-containers/vmlinux.container"

private struct RunSpecHeader: Decodable {
    let protocolVersion: Int?
}

private struct RunSpec: Codable, Sendable {
    let runtimeRoot: String
    let worktreePath: String
    let runtimeDirectory: String
    let workspaceTarget: String
    let workingDirectory: String
    let image: String
    let command: String
    let environment: [String: String]
    let containerPort: UInt16
    let cpus: Int
    let memoryMiB: UInt64
    let rootfsMiB: UInt64
    let logPath: String
}

private struct ProtocolEnvelope<T: Encodable>: Encodable {
    let protocolVersion: Int
    let runtimeVersion: String
    let result: T
}

private struct ProbeResult: Encodable {
    let ready: Bool
    let platform: String
    let architecture: String
    let kernelReady: Bool
    let entitlement: String
}

private struct ListeningResult: Encodable {
    let event: String
    let endpoint: String
    let pid: Int32
}

private struct LocalImageResult: Encodable {
    let reference: String
    let digest: String?
    let platform: String?

    init(_ image: Containerization.Image) {
        reference = image.reference
        digest = image.digest
        platform = image.descriptor.platform?.description
    }
}

private final class FileWriter: Writer, @unchecked Sendable {
    private let lock = NSLock()
    private let handle: FileHandle

    init(path: String) throws {
        let url = URL(fileURLWithPath: path)
        try FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        if !FileManager.default.fileExists(atPath: url.path) {
            _ = FileManager.default.createFile(atPath: url.path, contents: nil)
        }
        handle = try FileHandle(forWritingTo: url)
        try handle.seekToEnd()
    }

    func write(_ data: Data) throws {
        lock.lock()
        defer { lock.unlock() }
        try handle.write(contentsOf: data)
    }

    func close() throws {
        lock.lock()
        defer { lock.unlock() }
        try handle.synchronize()
    }
}

private final class LoopbackProxy: @unchecked Sendable {
    private let queue = DispatchQueue(label: "com.sdable.preview.proxy")
    private let listener: NWListener
    private let upstreamHost: NWEndpoint.Host
    private let upstreamPort: NWEndpoint.Port

    init(upstreamHost: String, upstreamPort: UInt16) throws {
        self.upstreamHost = NWEndpoint.Host(upstreamHost)
        guard let port = NWEndpoint.Port(rawValue: upstreamPort) else {
            throw RuntimeError("invalid upstream port")
        }
        self.upstreamPort = port
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: parameters)
    }

    func start() async throws -> UInt16 {
        try await withCheckedThrowingContinuation { continuation in
            let gate = ContinuationGate()
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready:
                    gate.runOnce {
                        guard let port = listener.port else {
                            continuation.resume(throwing: RuntimeError("loopback proxy did not receive a port"))
                            return
                        }
                        continuation.resume(returning: port.rawValue)
                    }
                case .failed(let error):
                    gate.runOnce {
                        continuation.resume(throwing: error)
                    }
                default:
                    break
                }
            }
            listener.newConnectionHandler = { [weak self] connection in
                self?.accept(connection)
            }
            listener.start(queue: queue)
        }
    }

    func stop() {
        listener.cancel()
    }

    private func accept(_ client: NWConnection) {
        let upstream = NWConnection(host: upstreamHost, port: upstreamPort, using: .tcp)
        client.start(queue: queue)
        upstream.start(queue: queue)
        pipe(from: client, to: upstream)
        pipe(from: upstream, to: client)
    }

    private func pipe(from source: NWConnection, to destination: NWConnection) {
        source.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { [self] data, _, complete, error in
            if let data, !data.isEmpty {
                destination.send(content: data, completion: .contentProcessed { [self] sendError in
                    if sendError == nil && !complete {
                        pipe(from: source, to: destination)
                    } else {
                        source.cancel()
                        destination.cancel()
                    }
                })
            } else if complete || error != nil {
                source.cancel()
                destination.cancel()
            } else {
                pipe(from: source, to: destination)
            }
        }
    }
}

private final class ContinuationGate: @unchecked Sendable {
    private let lock = NSLock()
    private var completed = false

    func runOnce(_ body: () -> Void) {
        lock.lock()
        guard !completed else {
            lock.unlock()
            return
        }
        completed = true
        lock.unlock()
        body()
    }
}

private final class SignalSourceStore: @unchecked Sendable {
    private let lock = NSLock()
    private var sources: [DispatchSourceSignal] = []

    func retain(_ source: DispatchSourceSignal) {
        lock.lock()
        sources.append(source)
        lock.unlock()
    }
}

private struct RuntimeError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

@main
private enum SdablePreviewHost {
    static func main() async {
        do {
            let arguments = Array(CommandLine.arguments.dropFirst())
            guard let command = arguments.first else {
                throw RuntimeError("expected command: probe, prepare, images, pull-image, or run")
            }
            switch command {
            case "probe":
                let root = try runtimeRoot(arguments: arguments, command: "probe")
                try writeEnvelope(
                    ProbeResult(
                        ready: ProcessInfo.processInfo.operatingSystemVersion.majorVersion >= 26,
                        platform: "macOS",
                        architecture: "arm64",
                        kernelReady: isKernelReady(root: root),
                        entitlement: "com.apple.security.virtualization"
                    )
                )
            case "prepare":
                let root = try runtimeRoot(arguments: arguments, command: "prepare")
                _ = try await ensureKernel(root: root)
                try writeEnvelope(
                    ProbeResult(
                        ready: true,
                        platform: "macOS",
                        architecture: "arm64",
                        kernelReady: true,
                        entitlement: "com.apple.security.virtualization"
                    )
                )
            case "images":
                let root = try runtimeRoot(arguments: arguments, command: "images")
                let images = try await imageStore(root: root).list()
                try writeEnvelope(
                    images
                        .map(LocalImageResult.init)
                        .sorted { $0.reference < $1.reference }
                )
            case "pull-image":
                guard arguments.count == 3 else {
                    throw RuntimeError("pull-image expects a runtime root and image reference")
                }
                let root = URL(fileURLWithPath: arguments[1], isDirectory: true)
                let image = try await imageStore(root: root).pull(reference: arguments[2])
                try writeEnvelope(LocalImageResult(image))
            case "run":
                guard arguments.count == 2 else {
                    throw RuntimeError("run expects exactly one spec path")
                }
                let data = try Data(contentsOf: URL(fileURLWithPath: arguments[1]))
                let decoder = JSONDecoder()
                guard try decoder.decode(RunSpecHeader.self, from: data).protocolVersion == protocolVersion else {
                    throw RuntimeError("Unsupported Web Preview host run protocol")
                }
                let spec = try decoder.decode(RunSpec.self, from: data)
                try await run(spec)
            default:
                throw RuntimeError("unknown command: \(command)")
            }
        } catch {
            FileHandle.standardError.write(Data("sdable-preview-host: \(error)\n".utf8))
            Foundation.exit(1)
        }
    }

    private static func runtimeRoot(arguments: [String], command: String) throws -> URL {
        guard arguments.count == 2 else {
            throw RuntimeError("\(command) expects exactly one runtime root")
        }
        return URL(fileURLWithPath: arguments[1], isDirectory: true)
    }

    private static func imageStore(root: URL) throws -> ImageStore {
        try ImageStore(path: root.appendingPathComponent("store", isDirectory: true))
    }

    private static func run(_ spec: RunSpec) async throws {
        let root = URL(fileURLWithPath: spec.runtimeRoot, isDirectory: true)
        let kernel = try await ensureKernel(root: root)
        let writer = try FileWriter(path: spec.logPath)
        defer { try? writer.close() }
        let network = try VmnetNetwork()
        let sharedStore = try imageStore(root: root)
        let image = try await sharedStore.get(reference: spec.image, pull: true)
        let initImage = try await sharedStore.getInitImage(reference: initfsReference)
        let instanceRoot = URL(fileURLWithPath: spec.runtimeDirectory, isDirectory: true)
            .appendingPathComponent("containerization", isDirectory: true)
        // Host admission has settled the previous registered generation. Its
        // private disks are disposable; the shared image store and run log stay.
        if FileManager.default.fileExists(atPath: instanceRoot.path) {
            try FileManager.default.removeItem(at: instanceRoot)
        }
        try FileManager.default.createDirectory(at: instanceRoot, withIntermediateDirectories: true)
        let initfs = try await initImage.initBlock(
            at: instanceRoot.appendingPathComponent("initfs.ext4"),
            for: .linuxArm
        )
        let runStore = try ImageStore(path: instanceRoot)
        var manager = try ContainerManager(
            kernel: Kernel(path: kernel, platform: .linuxArm),
            initfs: initfs,
            imageStore: runStore,
            network: network
        )
        let container = try await manager.create(
            "preview",
            image: image,
            rootfsSizeInBytes: spec.rootfsMiB * 1_048_576
        ) { config in
            config.cpus = spec.cpus
            config.memoryInBytes = spec.memoryMiB * 1_048_576
            config.mounts.append(
                Mount.share(source: spec.worktreePath, destination: spec.workspaceTarget)
            )
            config.mounts.append(Mount.share(source: spec.runtimeDirectory, destination: "/sdable-runtime"))
            config.process.arguments = ["/bin/sh", "-c", spec.command]
            config.process.workingDirectory = spec.workingDirectory
            config.process.environmentVariables.append(contentsOf: spec.environment.map { "\($0.key)=\($0.value)" })
            config.process.environmentVariables.append("PORT=\(spec.containerPort)")
            config.process.environmentVariables.append("HOST=0.0.0.0")
            config.process.stdout = writer
            config.process.stderr = writer
            config.useInit = true
        }
        guard let guestHost = container.interfaces.first?.ipv4Address.address.description else {
            throw RuntimeError("Preview Runtime did not receive a routable guest address")
        }
        let proxy = try LoopbackProxy(upstreamHost: guestHost, upstreamPort: spec.containerPort)
        let localPort = try await proxy.start()
        defer { proxy.stop() }

        try await container.create()
        try await container.start()
        installTerminationHandler(container: container)
        try writeEnvelope(
            ListeningResult(
                event: "listening",
                endpoint: "http://127.0.0.1:\(localPort)",
                pid: ProcessInfo.processInfo.processIdentifier
            )
        )
        let status = try await container.wait()
        try await container.stop()
        try manager.delete("preview")
        if status.exitCode != 0 {
            throw RuntimeError("preview process exited with code \(status.exitCode)")
        }
    }

    private static func installTerminationHandler(container: LinuxContainer) {
        signal(SIGTERM, SIG_IGN)
        signal(SIGINT, SIG_IGN)
        for signalValue in [SIGTERM, SIGINT] {
            let source = DispatchSource.makeSignalSource(signal: signalValue, queue: .global())
            source.setEventHandler {
                Task {
                    try? await container.kill(.term)
                }
            }
            source.resume()
            signalSources.retain(source)
        }
    }

    private static let signalSources = SignalSourceStore()

    private static func ensureKernel(root: URL) async throws -> URL {
        let destination = kernelPath(root: root)
        let marker = kernelDigestMarker(root: root)
        if destination.isFile,
           marker.isFile,
           try String(contentsOf: marker, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines) == kernelDigest
        {
            return destination
        }
        let directory = destination.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let temporary = directory.appendingPathComponent("kata-kernel.download")
        try? FileManager.default.removeItem(at: temporary)
        let (downloaded, response) = try await URLSession.shared.download(from: kernelURL)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw RuntimeError("kernel download returned a non-success response")
        }
        try FileManager.default.moveItem(at: downloaded, to: temporary)
        guard try sha256(temporary) == kernelDigest else {
            try? FileManager.default.removeItem(at: temporary)
            throw RuntimeError("kernel digest does not match the pinned runtime manifest")
        }
        try extractKernel(archive: temporary, destination: destination)
        try Data("\(kernelDigest)\n".utf8).write(to: marker, options: .atomic)
        try FileManager.default.removeItem(at: temporary)
        return destination
    }

    private static func kernelPath(root: URL) -> URL {
        root.appendingPathComponent("assets/kernel/vmlinux", isDirectory: false)
    }

    private static func kernelDigestMarker(root: URL) -> URL {
        root.appendingPathComponent("assets/kernel/source.sha256", isDirectory: false)
    }

    private static func isKernelReady(root: URL) -> Bool {
        let marker = kernelDigestMarker(root: root)
        guard kernelPath(root: root).isFile, marker.isFile else { return false }
        return (try? String(contentsOf: marker, encoding: .utf8)
            .trimmingCharacters(in: .whitespacesAndNewlines)) == kernelDigest
    }

    private static func extractKernel(archive: URL, destination: URL) throws {
        var target = kernelPathInArchive
        var reader = try ArchiveReader(file: archive)
        var (entry, data) = try reader.extractFile(path: target)
        if entry.fileType == .symbolicLink, let link = entry.symlinkTarget {
            target = URL(filePath: target)
                .deletingLastPathComponent()
                .appending(path: link)
                .standardized
                .relativePath
            reader = try ArchiveReader(file: archive)
            (_, data) = try reader.extractFile(path: target)
        }
        try data.write(to: destination, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: destination.path)
    }

    private static func sha256(_ url: URL) throws -> String {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var hash = SHA256()
        while let data = try handle.read(upToCount: 1024 * 1024), !data.isEmpty {
            hash.update(data: data)
        }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }

    private static func writeEnvelope<T: Encodable>(_ result: T) throws {
        let data = try JSONEncoder().encode(
            ProtocolEnvelope(protocolVersion: protocolVersion, runtimeVersion: runtimeVersion, result: result)
        )
        FileHandle.standardOutput.write(data)
        FileHandle.standardOutput.write(Data("\n".utf8))
    }
}

private extension URL {
    var isFile: Bool {
        FileManager.default.fileExists(atPath: path)
    }
}
