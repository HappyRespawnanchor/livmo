import SwiftUI

@main
public struct LivmoAppMain: App {
    @StateObject private var store = LivmoStore()
    @Environment(\.scenePhase) private var scenePhase

    public init() {}

    public var body: some Scene {
        WindowGroup {
            LivmoRootView()
                .environmentObject(store)
                .onOpenURL { url in
                    store.handleIncomingURL(url)
                }
                .onChange(of: scenePhase) { newPhase in
                    if newPhase == .active {
                        store.refreshGalleryPermissionOnForeground()
                    }
                }
        }
    }
}
