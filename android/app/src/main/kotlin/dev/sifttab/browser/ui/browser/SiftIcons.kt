package dev.sifttab.browser.ui.browser

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Lightweight custom Canvas icons for SiftTab Android (zero material-icons-extended bloat).
 */
@Composable
fun SiftBackIcon(tint: Color, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val stroke = Stroke(width = s * 0.11f, cap = StrokeCap.Round, join = StrokeJoin.Round)
    val p = Path().apply {
      moveTo(s * 0.62f, s * 0.22f)
      lineTo(s * 0.30f, s * 0.50f)
      lineTo(s * 0.62f, s * 0.78f)
    }
    drawPath(p, tint, style = stroke)
    drawLine(tint, Offset(s * 0.32f, s * 0.50f), Offset(s * 0.80f, s * 0.50f), strokeWidth = s * 0.10f, cap = StrokeCap.Round)
  }
}

@Composable
fun SiftForwardIcon(tint: Color, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val stroke = Stroke(width = s * 0.11f, cap = StrokeCap.Round, join = StrokeJoin.Round)
    val p = Path().apply {
      moveTo(s * 0.38f, s * 0.22f)
      lineTo(s * 0.70f, s * 0.50f)
      lineTo(s * 0.38f, s * 0.78f)
    }
    drawPath(p, tint, style = stroke)
    drawLine(tint, Offset(s * 0.20f, s * 0.50f), Offset(s * 0.68f, s * 0.50f), strokeWidth = s * 0.10f, cap = StrokeCap.Round)
  }
}

@Composable
fun SiftReloadIcon(tint: Color, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val pad = s * 0.18f
    drawArc(
      color = tint,
      startAngle = -35f,
      sweepAngle = 290f,
      useCenter = false,
      topLeft = Offset(pad, pad),
      size = Size(s - pad * 2, s - pad * 2),
      style = Stroke(width = s * 0.10f, cap = StrokeCap.Round),
    )
    val arrow = Path().apply {
      moveTo(s * 0.66f, s * 0.14f)
      lineTo(s * 0.84f, s * 0.30f)
      lineTo(s * 0.62f, s * 0.36f)
      close()
    }
    drawPath(arrow, tint)
  }
}

@Composable
fun SiftStarIcon(tint: Color, filled: Boolean, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val cx = s * 0.5f
    val cy = s * 0.52f
    val outer = s * 0.38f
    val inner = s * 0.17f
    val path = Path()
    for (i in 0 until 10) {
      val angle = Math.toRadians((i * 36 - 90).toDouble())
      val r = if (i % 2 == 0) outer else inner
      val x = (cx + kotlin.math.cos(angle) * r).toFloat()
      val y = (cy + kotlin.math.sin(angle) * r).toFloat()
      if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    path.close()
    if (filled) {
      drawPath(path, tint)
    } else {
      drawPath(path, tint, style = Stroke(width = s * 0.09f, join = StrokeJoin.Round))
    }
  }
}

@Composable
fun SiftShieldIcon(tint: Color, size: Dp = 15.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val p = Path().apply {
      moveTo(s * 0.50f, s * 0.10f)
      lineTo(s * 0.86f, s * 0.24f)
      lineTo(s * 0.86f, s * 0.52f)
      quadraticTo(s * 0.84f, s * 0.78f, s * 0.50f, s * 0.92f)
      quadraticTo(s * 0.16f, s * 0.78f, s * 0.14f, s * 0.52f)
      lineTo(s * 0.14f, s * 0.24f)
      close()
    }
    drawPath(p, tint, style = Stroke(width = s * 0.11f, join = StrokeJoin.Round))
  }
}

@Composable
fun SiftLockIcon(tint: Color, size: Dp = 15.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    drawArc(
      color = tint,
      startAngle = 180f,
      sweepAngle = 180f,
      useCenter = false,
      topLeft = Offset(s * 0.28f, s * 0.14f),
      size = Size(s * 0.44f, s * 0.40f),
      style = Stroke(width = s * 0.11f, cap = StrokeCap.Round),
    )
    drawRoundRect(
      color = tint,
      topLeft = Offset(s * 0.18f, s * 0.42f),
      size = Size(s * 0.64f, s * 0.46f),
      cornerRadius = CornerRadius(s * 0.10f, s * 0.10f),
    )
  }
}

@Composable
fun SiftKeyIcon(tint: Color, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val stroke = Stroke(width = s * 0.10f, cap = StrokeCap.Round)
    drawCircle(tint, radius = s * 0.18f, center = Offset(s * 0.30f, s * 0.52f), style = stroke)
    drawLine(tint, Offset(s * 0.48f, s * 0.52f), Offset(s * 0.86f, s * 0.52f), strokeWidth = s * 0.10f, cap = StrokeCap.Round)
    drawLine(tint, Offset(s * 0.72f, s * 0.52f), Offset(s * 0.72f, s * 0.68f), strokeWidth = s * 0.10f, cap = StrokeCap.Round)
    drawLine(tint, Offset(s * 0.84f, s * 0.52f), Offset(s * 0.84f, s * 0.64f), strokeWidth = s * 0.10f, cap = StrokeCap.Round)
  }
}

@Composable
fun SiftMenuIcon(tint: Color, size: Dp = 20.dp) {
  Canvas(modifier = Modifier.size(size)) {
    val s = this.size.minDimension
    val r = s * 0.085f
    drawCircle(tint, radius = r, center = Offset(s * 0.5f, s * 0.24f))
    drawCircle(tint, radius = r, center = Offset(s * 0.5f, s * 0.50f))
    drawCircle(tint, radius = r, center = Offset(s * 0.5f, s * 0.76f))
  }
}
