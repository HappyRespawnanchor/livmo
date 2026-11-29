package com.livmo.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.lifecycle.viewmodel.compose.viewModel
import com.livmo.app.data.ThemeMode
import com.livmo.app.ui.LivmoApp
import com.livmo.app.ui.theme.LivmoTheme
import com.livmo.app.viewmodel.LivmoViewModel

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val vm: LivmoViewModel = viewModel()
            val state by vm.uiState.collectAsState()
            val darkTheme = when (state.themeMode) {
                ThemeMode.System -> isSystemInDarkTheme()
                ThemeMode.Light -> false
                ThemeMode.Dark -> true
            }
            LivmoTheme(
                darkTheme = darkTheme,
                dynamicColor = state.dynamicColor,
            ) {
                LivmoApp(vm = vm)
            }
        }
    }
}
