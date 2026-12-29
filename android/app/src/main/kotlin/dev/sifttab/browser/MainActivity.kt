package dev.sifttab.browser

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import dev.sifttab.browser.ui.browser.BrowserApp
import dev.sifttab.browser.ui.browser.BrowserViewModel
import dev.sifttab.browser.ui.theme.SiftTabTheme

class MainActivity : ComponentActivity() {
  private val vm: BrowserViewModel by viewModels()

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    handleIncomingIntent(intent)
    setContent {
      val state by vm.state.collectAsState()
      val accentOverride = state.settings.accentColorHex.takeIf { it.length == 7 }?.let {
        try {
          Color(android.graphics.Color.parseColor(it))
        } catch (_: Exception) {
          null
        }
      }
      SiftTabTheme(darkTheme = state.settings.darkMode, accentOverride = accentOverride) {
        BrowserApp(vm = vm)
      }
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    handleIncomingIntent(intent)
  }

  private fun handleIncomingIntent(intent: Intent?) {
    val data = intent?.dataString ?: return
    if (data.startsWith("http://", ignoreCase = true) || data.startsWith("https://", ignoreCase = true)) {
      vm.navigate(data)
    }
  }
}
