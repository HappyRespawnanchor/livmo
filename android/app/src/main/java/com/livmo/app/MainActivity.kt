package com.livmo.app

import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.res.Configuration
import android.content.res.Resources
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.IntentCompat
import com.livmo.app.data.AppLanguage
import com.livmo.app.data.ThemeMode
import com.livmo.app.ui.LivmoApp
import com.livmo.app.ui.theme.LivmoTheme
import com.livmo.app.viewmodel.LivmoViewModel
import java.util.Locale

class MainActivity : ComponentActivity() {
    private val vm: LivmoViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) {
            dispatchShareIntent(intent)
        }
        setContent {
            val state by vm.uiState.collectAsState()
            val darkTheme = when (state.themeMode) {
                ThemeMode.System -> isSystemInDarkTheme()
                ThemeMode.Light -> false
                ThemeMode.Dark -> true
            }

            val baseContext = LocalContext.current
            val baseConfig = LocalConfiguration.current
            val (localizedConfig, localizedContext) = remember(baseContext, baseConfig, state.appLanguage) {
                when (state.appLanguage) {
                    AppLanguage.System -> baseConfig to baseContext
                    AppLanguage.Zh -> {
                        val cfg = Configuration(baseConfig).apply { setLocale(Locale.SIMPLIFIED_CHINESE) }
                        val res = baseContext.createConfigurationContext(cfg).resources
                        cfg to LocalizedContextWrapper(baseContext, res)
                    }
                    AppLanguage.En -> {
                        val cfg = Configuration(baseConfig).apply { setLocale(Locale.ENGLISH) }
                        val res = baseContext.createConfigurationContext(cfg).resources
                        cfg to LocalizedContextWrapper(baseContext, res)
                    }
                }
            }

            CompositionLocalProvider(
                LocalConfiguration provides localizedConfig,
                LocalContext provides localizedContext,
            ) {
                LivmoTheme(
                    darkTheme = darkTheme,
                    dynamicColor = state.dynamicColor,
                ) {
                    LivmoApp(vm = vm)
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        vm.refreshGalleryPermission()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        dispatchShareIntent(intent)
    }

    private fun dispatchShareIntent(intent: Intent?) {
        if (intent == null) return
        val uris: List<Uri> = when (intent.action) {
            Intent.ACTION_SEND -> {
                listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            }
            else -> emptyList()
        }
        if (uris.isNotEmpty()) {
            vm.handleSharedUris(uris)
            intent.action = null
        }
    }
}

private class LocalizedContextWrapper(
    base: Context,
    private val overrideResources: Resources,
) : ContextWrapper(base) {
    override fun getResources(): Resources = overrideResources
}
