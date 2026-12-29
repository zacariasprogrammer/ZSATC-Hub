import SwiftUI

@main
struct ZSATCKDPTrackerApp: App {
    @StateObject private var store = TrackerStore()
    var body: some Scene {
        WindowGroup {
            ContentView().environmentObject(store)
                .preferredColorScheme(.dark)
        }
    }
}
