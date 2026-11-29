// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Livmo",
    defaultLocalization: "en",
    platforms: [
        .iOS(.v16),
    ],
    products: [
        .library(
            name: "LivmoApp",
            targets: ["LivmoApp"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "LivmoFFIBinary",
            path: "Frameworks/LivmoFFI.xcframework"
        ),
        .target(
            name: "LivmoFFI",
            dependencies: ["LivmoFFIBinary"]
        ),
        .target(
            name: "LivmoApp",
            dependencies: ["LivmoFFI"],
            resources: [
                .process("Resources"),
            ],
            linkerSettings: [
                .linkedFramework("AVFoundation"),
                .linkedFramework("ImageIO"),
                .linkedFramework("Photos"),
                .linkedFramework("PhotosUI"),
                .linkedFramework("UniformTypeIdentifiers"),
            ]
        ),
    ]
)
