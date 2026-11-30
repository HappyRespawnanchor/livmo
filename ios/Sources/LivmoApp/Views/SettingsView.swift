import SwiftUI
#if canImport(LivmoFFI)
import LivmoFFI
#endif

struct SettingsView: View {
    @EnvironmentObject private var store: LivmoStore
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        LivmoNavigationContainer {
            Form {
                if let msg = store.settingsMessage {
                    Section {
                        HStack(spacing: 8) {
                            Image(systemName: "checkmark.circle.fill")
                                .foregroundStyle(Color.livmoAccent)
                            Text(msg)
                                .font(.subheadline)
                        }
                    }
                }

                Section(L10n.sectionConversion) {
                    Toggle(isOn: $store.compatMode) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.compatMode)
                            Text(L10n.compatSubtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Toggle(isOn: $store.autoSaveToGallery) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.autoSaveGallery)
                            Text(L10n.autoSaveSubtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Picker(L10n.targetFormatTitle, selection: Binding(
                        get: { store.targetFormat },
                        set: { store.targetFormat = $0 }
                    )) {
                        Text(L10n.targetFormatAuto).tag(TargetFormat.auto)
                        Text(L10n.targetFormatLive).tag(TargetFormat.livePhoto)
                        Text(L10n.targetFormatMotion).tag(TargetFormat.motionPhoto)
                        Text(L10n.targetFormatHuawei).tag(TargetFormat.huaweiLive)
                    }
                    .pickerStyle(.menu)
                }

                Section(L10n.sectionAppearance) {
                    Picker(L10n.themeModeTitle, selection: Binding(
                        get: { store.themeMode },
                        set: { store.themeMode = $0 }
                    )) {
                        Text(L10n.themeSystem).tag(ThemeMode.system)
                        Text(L10n.themeLight).tag(ThemeMode.light)
                        Text(L10n.themeDark).tag(ThemeMode.dark)
                    }
                    .pickerStyle(.menu)
                    Picker(L10n.languageTitle, selection: Binding(
                        get: { store.appLanguage },
                        set: { store.appLanguage = $0 }
                    )) {
                        Text(L10n.languageSystem).tag(AppLanguage.system)
                        Text(L10n.languageZh).tag(AppLanguage.zh)
                        Text(L10n.languageEn).tag(AppLanguage.en)
                    }
                    .pickerStyle(.menu)
                }

                Section(L10n.sectionStorage) {
                    if store.hasGalleryPermission {
                        Button {
                            store.forceFullGalleryRescan()
                            dismiss()
                        } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(L10n.rebuildIndex)
                                        .foregroundStyle(.primary)
                                    Text(L10n.rebuildIndexDesc)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                Image(systemName: "arrow.clockwise")
                            }
                        }
                    }

                    Button {
                        store.clearAppCache()
                    } label: {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(L10n.clearCache)
                                    .foregroundStyle(.primary)
                                Text(
                                    L10n.s(
                                        "当前占用约 \(formatByteCount(UInt64(max(0, store.cacheSizeBytes))))（可安全释放）",
                                        "Cached work & index files: \(formatByteCount(UInt64(max(0, store.cacheSizeBytes))))"
                                    )
                                )
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Image(systemName: "trash")
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                Section(L10n.sectionAbout) {
                    HStack(spacing: 12) {
                        ZStack {
                            RoundedRectangle(cornerRadius: 12)
                                .fill(Color.livmoAccent.opacity(0.16))
                                .frame(width: 44, height: 44)
                            Image(systemName: "photo.circle.fill")
                                .font(.title2)
                                .foregroundStyle(Color.livmoAccent)
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.appName)
                                .font(.headline)
                            Text(L10n.versionEngine(appVersion: Self.iosAppVersion, coreVersion: Self.rustCoreVersion))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            Text(L10n.licenseMit)
                                .font(.caption2)
                                .foregroundStyle(Color.livmoAccent)
                        }
                    }
                    .padding(.vertical, 4)

                    NavigationLink {
                        OpenSourceLicensesView()
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.openSourceLicenses)
                            Text(L10n.openSourceLicensesDesc)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }
            .navigationTitle(L10n.settingsTitle)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    Button(L10n.s("完成", "Done")) { dismiss() }
                }
            }
            .tint(Color.livmoAccent)
            .onAppear { store.refreshCacheSize() }
        }
    }

    private static var iosAppVersion: String {
        (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "0.1.0"
    }

    private static var rustCoreVersion: String {
        #if canImport(LivmoFFI)
        return coreVersion()
        #else
        return "0.1.0"
        #endif
    }
}
