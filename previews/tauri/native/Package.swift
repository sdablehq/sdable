// swift-tools-version: 6.2
import PackageDescription
import Foundation

let packageRoot = URL(fileURLWithPath: #filePath).deletingLastPathComponent().path
let package = Package(
    name: "SdableTauriPreviewHelpers",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "process-path", targets: ["ProcessPath"]),
        .executable(name: "preview-agent-indicator", targets: ["PreviewAgentIndicator"]),
    ],
    targets: [
        .executableTarget(name: "ProcessPath"),
        .executableTarget(
            name: "PreviewAgentIndicator",
            swiftSettings: [.unsafeFlags(["-parse-as-library"])],
            linkerSettings: [.unsafeFlags(["-Xlinker", "-sectcreate", "-Xlinker", "__TEXT", "-Xlinker", "__info_plist", "-Xlinker", packageRoot + "/Resources/Info.plist"])]
        ),
        .testTarget(
            name: "PreviewAgentIndicatorTests",
            dependencies: ["PreviewAgentIndicator"]
        ),
    ],
    swiftLanguageModes: [.v5]
)
