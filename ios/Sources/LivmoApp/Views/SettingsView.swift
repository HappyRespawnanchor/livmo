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
                    .tint(Color.livmoAccent)
                    Toggle(isOn: $store.autoSaveToGallery) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(L10n.autoSaveGallery)
                            Text(L10n.autoSaveSubtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .tint(Color.livmoAccent)
                    SettingsMenuRow(
                        title: L10n.targetFormatTitle,
                        selection: Binding(
                            get: { store.targetFormat },
                            set: { store.targetFormat = $0 }
                        ),
                        options: [
                            (TargetFormat.auto, L10n.targetFormatAuto),
                            (TargetFormat.livePhoto, L10n.targetFormatLive),
                            (TargetFormat.motionPhoto, L10n.targetFormatMotion),
                            (TargetFormat.huaweiLive, L10n.targetFormatHuawei),
                            (TargetFormat.vivoLive, L10n.targetFormatVivo),
                        ]
                    )
                }

                Section(L10n.sectionAppearance) {
                    SettingsMenuRow(
                        title: L10n.themeModeTitle,
                        selection: Binding(
                            get: { store.themeMode },
                            set: { store.themeMode = $0 }
                        ),
                        options: [
                            (ThemeMode.system, L10n.themeSystem),
                            (ThemeMode.light, L10n.themeLight),
                            (ThemeMode.dark, L10n.themeDark),
                        ]
                    )
                    SettingsMenuRow(
                        title: L10n.languageTitle,
                        selection: Binding(
                            get: { store.appLanguage },
                            set: { store.appLanguage = $0 }
                        ),
                        options: [
                            (AppLanguage.system, L10n.languageSystem),
                            (AppLanguage.zh, L10n.languageZh),
                            (AppLanguage.en, L10n.languageEn),
                        ]
                    )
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
                                    .foregroundStyle(Color.livmoAccent)
                            }
                        }
                        .buttonStyle(.plain)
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
                                .foregroundStyle(.red)
                        }
                    }
                    .buttonStyle(.plain)
                }

                Section(L10n.sectionAbout) {
                    HStack(spacing: 12) {
                        ZStack {
                            RoundedRectangle(cornerRadius: 12)
                                .fill(Color.livmoAccent.opacity(0.16))
                                .frame(width: 44, height: 44)
                            LivmoMarkView(size: 26)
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
                                .foregroundStyle(.secondary)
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
                        .tint(Color.livmoAccent)
                }
            }
            .onAppear { store.refreshCacheSize() }
        }
        .tint(.primary)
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

private struct SettingsMenuRow<Value: Hashable>: View {
    let title: String
    @Binding var selection: Value
    let options: [(Value, String)]

    private var selectedLabel: String {
        options.first(where: { $0.0 == selection })?.1 ?? ""
    }

    var body: some View {
        if #available(iOS 16.0, *) {
            Picker(title, selection: $selection) {
                ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                    Text(option.1).tag(option.0)
                }
            }
            .pickerStyle(.menu)
            .tint(.secondary)
        } else {
            HStack {
                Text(title)
                Spacer()
                Menu {
                    ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                        Button {
                            selection = option.0
                        } label: {
                            if option.0 == selection {
                                Label(option.1, systemImage: "checkmark")
                            } else {
                                Text(option.1)
                            }
                        }
                    }
                } label: {
                    HStack(spacing: 4) {
                        Text(selectedLabel)
                            .foregroundStyle(.secondary)
                        Image(systemName: "chevron.up.chevron.down")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.secondary)
                    }
                }
                .tint(.primary)
            }
        }
    }
}
