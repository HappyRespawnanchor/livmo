package com.livmo.app.data

import android.content.Context

enum class ThemeMode {
    System,
    Light,
    Dark,
}

enum class AppLanguage {
    System,
    Zh,
    En,
}

enum class TargetFormat {
    Auto,
    LivePhoto,
    MotionPhoto,
    HuaweiLive,
    VivoLive,
}

object AppPreferences {
    private const val PREFS_NAME = "livmo_prefs"
    private const val KEY_COMPAT_MODE = "compat_mode"
    private const val KEY_AUTO_SAVE = "auto_save_gallery"
    private const val KEY_TARGET_FORMAT = "target_format"
    private const val KEY_THEME_MODE = "theme_mode"
    private const val KEY_DYNAMIC_COLOR = "dynamic_color"
    private const val KEY_APP_LANGUAGE = "app_language"

    private fun prefs(context: Context) =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun isCompatMode(context: Context): Boolean =
        prefs(context).getBoolean(KEY_COMPAT_MODE, true)

    fun setCompatMode(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_COMPAT_MODE, enabled).apply()
    }

    fun isAutoSaveToGallery(context: Context): Boolean =
        prefs(context).getBoolean(KEY_AUTO_SAVE, true)

    fun setAutoSaveToGallery(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_AUTO_SAVE, enabled).apply()
    }

    fun getThemeMode(context: Context): ThemeMode {
        val raw = prefs(context).getString(KEY_THEME_MODE, ThemeMode.System.name)
        return runCatching { ThemeMode.valueOf(raw ?: ThemeMode.System.name) }
            .getOrDefault(ThemeMode.System)
    }

    fun setThemeMode(context: Context, mode: ThemeMode) {
        prefs(context).edit().putString(KEY_THEME_MODE, mode.name).apply()
    }

    fun isDynamicColor(context: Context): Boolean =
        prefs(context).getBoolean(KEY_DYNAMIC_COLOR, false)

    fun setDynamicColor(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_DYNAMIC_COLOR, enabled).apply()
    }

    fun getAppLanguage(context: Context): AppLanguage {
        val raw = prefs(context).getString(KEY_APP_LANGUAGE, AppLanguage.System.name)
        return runCatching { AppLanguage.valueOf(raw ?: AppLanguage.System.name) }
            .getOrDefault(AppLanguage.System)
    }

    fun setAppLanguage(context: Context, language: AppLanguage) {
        prefs(context).edit().putString(KEY_APP_LANGUAGE, language.name).apply()
    }

    fun getTargetFormat(context: Context): TargetFormat {
        val raw = prefs(context).getString(KEY_TARGET_FORMAT, TargetFormat.Auto.name)
        return runCatching { TargetFormat.valueOf(raw ?: TargetFormat.Auto.name) }
            .getOrDefault(TargetFormat.Auto)
    }

    fun setTargetFormat(context: Context, format: TargetFormat) {
        prefs(context).edit().putString(KEY_TARGET_FORMAT, format.name).apply()
    }
}
