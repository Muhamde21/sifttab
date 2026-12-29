package dev.sifttab.browser.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val SiftTeal = Color(0xFF12A594)
val SiftTealDark = Color(0xFF0E8A7C)

private val SiftDarkScheme = darkColorScheme(
  primary = SiftTeal,
  onPrimary = Color(0xFF061614),
  background = Color(0xFF0F1115),
  onBackground = Color(0xFFF2F4F8),
  surface = Color(0xFF171A21),
  onSurface = Color(0xFFF2F4F8),
  surfaceVariant = Color(0xFF1F232C),
  onSurfaceVariant = Color(0xFF9AA0AB),
  outline = Color(0xFF2D3340),
  error = Color(0xFFE5484D),
)

private val SiftLightScheme = lightColorScheme(
  primary = SiftTealDark,
  onPrimary = Color.White,
  background = Color(0xFFF8F9FB),
  onBackground = Color(0xFF14161A),
  surface = Color.White,
  onSurface = Color(0xFF14161A),
  surfaceVariant = Color(0xFFEEF1F5),
  onSurfaceVariant = Color(0xFF5A6270),
  outline = Color(0xFFD6DCE6),
  error = Color(0xFFD93025),
)

@Composable
fun SiftTabTheme(
  darkTheme: Boolean = true,
  accentOverride: Color? = null,
  content: @Composable () -> Unit,
) {
  val base = if (darkTheme) SiftDarkScheme else SiftLightScheme
  val scheme = if (accentOverride != null) {
    val hsv = FloatArray(3)
    android.graphics.Color.RGBToHSV(
      (accentOverride.red * 255).toInt(),
      (accentOverride.green * 255).toInt(),
      (accentOverride.blue * 255).toInt(),
      hsv,
    )
    val h = hsv[0]
    if (darkTheme) {
      base.copy(
        primary = accentOverride,
        secondary = accentOverride,
        background = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.28f, 0.09f))),
        surface = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.26f, 0.13f))),
        surfaceVariant = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.24f, 0.18f))),
        outline = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.22f, 0.26f))),
      )
    } else {
      base.copy(
        primary = accentOverride,
        secondary = accentOverride,
        background = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.08f, 0.97f))),
        surface = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.05f, 0.99f))),
        surfaceVariant = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.11f, 0.92f))),
        outline = Color(android.graphics.Color.HSVToColor(floatArrayOf(h, 0.14f, 0.84f))),
      )
    }
  } else {
    base
  }
  MaterialTheme(
    colorScheme = scheme,
    typography = Typography,
    content = content,
  )
}
