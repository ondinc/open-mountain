// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "OpenMountainKit",
    platforms: [
        .iOS(.v15),
        .macOS(.v13),
    ],
    products: [
        .library(
            name: "OpenMountainKit",
            targets: ["OpenMountainKit"]
        ),
    ],
    targets: [
        .target(
            name: "OpenMountainKit",
            path: "sdk/swift/Sources/OpenMountainKit"
        ),
        .testTarget(
            name: "OpenMountainKitTests",
            dependencies: ["OpenMountainKit"],
            path: "sdk/swift/Tests/OpenMountainKitTests"
        ),
    ]
)
