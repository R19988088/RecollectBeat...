package io.recollectbeat.player.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/**
 * Placeholder palette in the parchment / gold register of the web skin. A tonal palette seeded
 * from the real skin colours replaces these constants with the Material 3 Expressive colour
 * system in milestone A5.
 */
private val ParchmentGold = Color
private val ParchmentGoldDim = Color
private val DeepBrown = Color
private val Walnut = Color
private val Ink = Color
private val MutedInk = Color
private val Ruby = Color
private val Sapphire = Color

private val RecollectBeatDarkScheme =
    darkColorScheme(
        primary = ParchmentGold,
        onPrimary = DeepBrown,
        primaryContainer = ParchmentGoldDim,
        onPrimaryContainer = DeepBrown,
        secondary = MutedInk,
        onSecondary = DeepBrown,
        tertiary = Sapphire,
        error = Ruby,
        background = DeepBrown,
        onBackground = Ink,
        surface = DeepBrown,
        onSurface = Ink,
        surfaceVariant = Walnut,
        onSurfaceVariant = MutedInk,
        surfaceContainer = Walnut,
 surfaceContainerHigh = Color,
 surfaceContainerHighest = Color,
    )

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun RecollectBeatTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = RecollectBeatDarkScheme,
        motionScheme = MotionScheme.expressive(),
        shapes = Shapes(),
        content = content,
    )
}
