// swift-tools-version: 6.2

import PackageDescription

let package = Package(
    name: "SdablePreviewHost",
    platforms: [.macOS("26.0")],
    products: [
        .executable(name: "sdable-preview-host", targets: ["SdablePreviewHost"]),
    ],
    dependencies: [
        .package(
            url: "https://github.com/apple/containerization.git",
            exact: "0.40.1"
        ),
    ],
    targets: [
        .executableTarget(
            name: "SdablePreviewHost",
            dependencies: [
                .product(name: "Containerization", package: "containerization"),
                .product(name: "ContainerizationArchive", package: "containerization"),
                .product(name: "ContainerizationExtras", package: "containerization"),
            ]
        ),
    ]
)
