import SwiftUI

@main
public struct LivmoAppMain: App {
    @StateObject private var store = LivmoStore()

    public init() {}

    public var body: some Scene {
        WindowGroup {
            LivmoRootView()
                .environmentObject(store)
                .onOpenURL { url in
                    store.handleIncomingURL(url)
                }
        }
    }
}
