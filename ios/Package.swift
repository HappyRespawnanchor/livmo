// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Livmo",
    defaultLocalization: "en",
    platforms: [
        .iOS(.v15),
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
            exclude: [
                "Resources/Assets.xcassets",
            ],
            resources: [
                .process("Resources/Localizations"),
            ],
            linkerSettings: [
                .linkedFramework("AVFoundation"),
                .linkedFramework("AVKit"),
                .linkedFramework("ImageIO"),
                .linkedFramework("Photos"),
                .linkedFramework("PhotosUI"),
                .linkedFramework("UniformTypeIdentifiers"),
                .unsafeFlags([
                    "-Xlinker", "-weak_framework", "-Xlinker", "AppIntents",
                    "-Xlinker", "-weak_framework", "-Xlinker", "CoreTransferable",
                    "-Xlinker", "-weak_framework", "-Xlinker", "_PhotosUI_SwiftUI",
                ]),
            ]
        ),
        .testTarget(
            name: "LivmoAppTests",
            dependencies: ["LivmoApp"]
        ),
    ]
)
