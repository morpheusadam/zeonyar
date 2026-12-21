// swift-tools-version:5.3
import PackageDescription

let package = Package(
    name: "tauri-plugin-wpyar-biometric",
    platforms: [.macOS(.v10_13), .iOS(.v13)],
    products: [
        .library(name: "tauri-plugin-wpyar-biometric", type: .static, targets: ["tauri-plugin-wpyar-biometric"])
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api")
    ],
    targets: [
        .target(
            name: "tauri-plugin-wpyar-biometric",
            dependencies: [.byName(name: "Tauri")],
            path: "Sources")
    ]
)
