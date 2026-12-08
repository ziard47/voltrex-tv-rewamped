package com.voltrexdigital.voltrextv.ui

import android.view.KeyEvent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.tv.material3.Border
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.Surface
import androidx.tv.material3.Text

object VoltrexColors {
    val PrimaryAccent = Color(0xFF03C988)
    val MainBg = Color(0xFF0D1117)
    val SidebarBg = Color(0xFF131820)
    val CardBg = Color(0xFF1C232D)
    val HoverBg = Color(0xFF252F3B)
    val SelectedBg = Color(0xFF19382F)
    val TextPrimary = Color(0xFFFFFFFF)
    val TextSecondary = Color(0xFF9CA3AF)
    val Border = Color(0xFF29323D)
    val Favourite = Color(0xFFFFD54F)
    val Error = Color(0xFFEF4444)
}

@Composable
fun VoltrexButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    active: Boolean = false,
    textColor: Color = VoltrexColors.TextPrimary,
    fontSizeSp: Int = 13,
) {
    var isFocused by remember { mutableStateOf(false) }

    Button(
        onClick = onClick,
        modifier = modifier.onFocusChanged { isFocused = it.isFocused },
        scale = ButtonDefaults.scale(focusedScale = 1.0f),
        shape = ButtonDefaults.shape(RoundedCornerShape(8.dp)),
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
        colors = ButtonDefaults.colors(
            containerColor = if (active) VoltrexColors.SelectedBg else VoltrexColors.CardBg,
            contentColor = textColor,
            focusedContainerColor = VoltrexColors.HoverBg,
            focusedContentColor = VoltrexColors.PrimaryAccent,
            pressedContainerColor = VoltrexColors.SelectedBg,
            pressedContentColor = VoltrexColors.PrimaryAccent,
        ),
        border = ButtonDefaults.border(
            border = Border(
                BorderStroke(
                    1.dp,
                    if (active) VoltrexColors.PrimaryAccent else VoltrexColors.Border,
                )
            ),
            focusedBorder = Border(BorderStroke(2.dp, VoltrexColors.PrimaryAccent)),
        ),
    ) {
        Text(
            text = text,
            color = if (isFocused) VoltrexColors.PrimaryAccent else textColor,
            fontSize = fontSizeSp.sp,
            fontWeight = if (active || isFocused) FontWeight.SemiBold else FontWeight.Medium,
        )
    }
}

enum class VoltrexIconKind {
    SEARCH,
    SETTINGS,
    CLOSE,
    CLEAR,
    REFRESH,
    BACK,
    PREV,
    PLAY,
    PAUSE,
    NEXT,
    VOLUME_ON,
    VOLUME_MUTE,
}

@Composable
fun VoltrexIconButton(
    kind: VoltrexIconKind,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    active: Boolean = false,
    tint: Color = VoltrexColors.TextPrimary,
) {
    var isFocused by remember { mutableStateOf(false) }
    val iconColor = when {
        isFocused -> VoltrexColors.PrimaryAccent
        active && tint != VoltrexColors.TextPrimary -> tint
        active -> VoltrexColors.PrimaryAccent
        else -> tint
    }

    Button(
        onClick = onClick,
        modifier = modifier
            .size(38.dp)
            .onFocusChanged { isFocused = it.isFocused },
        scale = ButtonDefaults.scale(focusedScale = 1.0f),
        shape = ButtonDefaults.shape(RoundedCornerShape(8.dp)),
        contentPadding = PaddingValues(0.dp),
        colors = ButtonDefaults.colors(
            containerColor = if (active) VoltrexColors.SelectedBg else VoltrexColors.CardBg,
            contentColor = iconColor,
            focusedContainerColor = VoltrexColors.HoverBg,
            focusedContentColor = VoltrexColors.PrimaryAccent,
            pressedContainerColor = VoltrexColors.SelectedBg,
            pressedContentColor = VoltrexColors.PrimaryAccent,
        ),
        border = ButtonDefaults.border(
            border = Border(
                BorderStroke(
                    1.dp,
                    if (active) VoltrexColors.PrimaryAccent else VoltrexColors.Border,
                )
            ),
            focusedBorder = Border(BorderStroke(2.dp, VoltrexColors.PrimaryAccent)),
        ),
    ) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Canvas(modifier = Modifier.size(18.dp)) {
                val stroke = Stroke(width = 2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
                val w = size.width
                val h = size.height
                when (kind) {
                    VoltrexIconKind.SEARCH -> {
                        val r = size.minDimension * 0.34f
                        val cx = w * 0.42f
                        val cy = h * 0.42f
                        drawCircle(color = iconColor, radius = r, center = Offset(cx, cy), style = stroke)
                        drawLine(
                            color = iconColor,
                            start = Offset(cx + r * 0.72f, cy + r * 0.72f),
                            end = Offset(w * 0.88f, h * 0.88f),
                            strokeWidth = 2.2.dp.toPx(),
                            cap = StrokeCap.Round,
                        )
                    }
                    VoltrexIconKind.SETTINGS -> {
                        val c = Offset(w / 2f, h / 2f)
                        val rInner = size.minDimension * 0.18f
                        val rOuter = size.minDimension * 0.34f
                        drawCircle(color = iconColor, radius = rInner, center = c, style = stroke)
                        drawCircle(color = iconColor, radius = rOuter, center = c, style = stroke)
                        for (i in 0 until 6) {
                            val angle = Math.toRadians(i * 60.0)
                            val dx = kotlin.math.cos(angle).toFloat()
                            val dy = kotlin.math.sin(angle).toFloat()
                            drawLine(
                                color = iconColor,
                                start = Offset(c.x + dx * rOuter * 0.85f, c.y + dy * rOuter * 0.85f),
                                end = Offset(c.x + dx * (size.minDimension * 0.48f), c.y + dy * (size.minDimension * 0.48f)),
                                strokeWidth = 2.2.dp.toPx(),
                                cap = StrokeCap.Round,
                            )
                        }
                    }
                    VoltrexIconKind.CLOSE -> {
                        val pad = size.minDimension * 0.22f
                        drawLine(iconColor, Offset(pad, pad), Offset(w - pad, h - pad), 2.2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, Offset(w - pad, pad), Offset(pad, h - pad), 2.2.dp.toPx(), StrokeCap.Round)
                    }
                    VoltrexIconKind.CLEAR -> {
                        // Backspace / clear-input icon: left-pointing tag + small inner X
                        val outline = Path().apply {
                            moveTo(w * 0.14f, h * 0.5f)
                            lineTo(w * 0.36f, h * 0.22f)
                            lineTo(w * 0.88f, h * 0.22f)
                            lineTo(w * 0.88f, h * 0.78f)
                            lineTo(w * 0.36f, h * 0.78f)
                            close()
                        }
                        drawPath(outline, color = iconColor, style = stroke)
                        drawLine(iconColor, Offset(w * 0.48f, h * 0.38f), Offset(w * 0.72f, h * 0.62f), 2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, Offset(w * 0.72f, h * 0.38f), Offset(w * 0.48f, h * 0.62f), 2.dp.toPx(), StrokeCap.Round)
                    }
                    VoltrexIconKind.REFRESH -> {
                        val pad = size.minDimension * 0.16f
                        drawArc(
                            color = iconColor,
                            startAngle = -45f,
                            sweepAngle = 290f,
                            useCenter = false,
                            topLeft = Offset(pad, pad),
                            size = Size(w - pad * 2, h - pad * 2),
                            style = stroke,
                        )
                        val tip = Offset(w * 0.84f, h * 0.28f)
                        drawLine(iconColor, tip, Offset(w * 0.62f, h * 0.24f), 2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, tip, Offset(w * 0.86f, h * 0.48f), 2.dp.toPx(), StrokeCap.Round)
                    }
                    VoltrexIconKind.BACK -> {
                        drawLine(iconColor, Offset(w * 0.82f, h * 0.5f), Offset(w * 0.2f, h * 0.5f), 2.2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, Offset(w * 0.46f, h * 0.22f), Offset(w * 0.18f, h * 0.5f), 2.2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, Offset(w * 0.46f, h * 0.78f), Offset(w * 0.18f, h * 0.5f), 2.2.dp.toPx(), StrokeCap.Round)
                    }
                    VoltrexIconKind.PLAY -> {
                        val path = Path().apply {
                            moveTo(w * 0.28f, h * 0.18f)
                            lineTo(w * 0.82f, h * 0.5f)
                            lineTo(w * 0.28f, h * 0.82f)
                            close()
                        }
                        drawPath(path, color = iconColor)
                    }
                    VoltrexIconKind.PAUSE -> {
                        val barW = w * 0.2f
                        drawRoundRect(
                            color = iconColor,
                            topLeft = Offset(w * 0.22f, h * 0.18f),
                            size = Size(barW, h * 0.64f),
                            cornerRadius = CornerRadius(2.dp.toPx()),
                        )
                        drawRoundRect(
                            color = iconColor,
                            topLeft = Offset(w * 0.58f, h * 0.18f),
                            size = Size(barW, h * 0.64f),
                            cornerRadius = CornerRadius(2.dp.toPx()),
                        )
                    }
                    VoltrexIconKind.PREV -> {
                        drawLine(iconColor, Offset(w * 0.22f, h * 0.2f), Offset(w * 0.22f, h * 0.8f), 2.4.dp.toPx(), StrokeCap.Round)
                        val path = Path().apply {
                            moveTo(w * 0.8f, h * 0.2f)
                            lineTo(w * 0.34f, h * 0.5f)
                            lineTo(w * 0.8f, h * 0.8f)
                            close()
                        }
                        drawPath(path, color = iconColor)
                    }
                    VoltrexIconKind.NEXT -> {
                        drawLine(iconColor, Offset(w * 0.78f, h * 0.2f), Offset(w * 0.78f, h * 0.8f), 2.4.dp.toPx(), StrokeCap.Round)
                        val path = Path().apply {
                            moveTo(w * 0.2f, h * 0.2f)
                            lineTo(w * 0.66f, h * 0.5f)
                            lineTo(w * 0.2f, h * 0.8f)
                            close()
                        }
                        drawPath(path, color = iconColor)
                    }
                    VoltrexIconKind.VOLUME_ON -> {
                        val body = Path().apply {
                            moveTo(w * 0.14f, h * 0.38f)
                            lineTo(w * 0.34f, h * 0.38f)
                            lineTo(w * 0.56f, h * 0.18f)
                            lineTo(w * 0.56f, h * 0.82f)
                            lineTo(w * 0.34f, h * 0.62f)
                            lineTo(w * 0.14f, h * 0.62f)
                            close()
                        }
                        drawPath(body, color = iconColor)
                        drawArc(
                            color = iconColor,
                            startAngle = -45f,
                            sweepAngle = 90f,
                            useCenter = false,
                            topLeft = Offset(w * 0.5f, h * 0.28f),
                            size = Size(w * 0.26f, h * 0.44f),
                            style = stroke,
                        )
                        drawArc(
                            color = iconColor,
                            startAngle = -50f,
                            sweepAngle = 100f,
                            useCenter = false,
                            topLeft = Offset(w * 0.52f, h * 0.14f),
                            size = Size(w * 0.42f, h * 0.72f),
                            style = stroke,
                        )
                    }
                    VoltrexIconKind.VOLUME_MUTE -> {
                        val body = Path().apply {
                            moveTo(w * 0.14f, h * 0.38f)
                            lineTo(w * 0.34f, h * 0.38f)
                            lineTo(w * 0.56f, h * 0.18f)
                            lineTo(w * 0.56f, h * 0.82f)
                            lineTo(w * 0.34f, h * 0.62f)
                            lineTo(w * 0.14f, h * 0.62f)
                            close()
                        }
                        drawPath(body, color = iconColor)
                        drawLine(iconColor, Offset(w * 0.68f, h * 0.34f), Offset(w * 0.9f, h * 0.66f), 2.2.dp.toPx(), StrokeCap.Round)
                        drawLine(iconColor, Offset(w * 0.9f, h * 0.34f), Offset(w * 0.68f, h * 0.66f), 2.2.dp.toPx(), StrokeCap.Round)
                    }
                }
            }
        }
    }
}

@Composable
fun VoltrexVolumeSlider(
    volumePercent: Int,
    isMuted: Boolean,
    onVolumeChange: (Int) -> Unit,
    onInteract: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var isFocused by remember { mutableStateOf(false) }
    val maxVol = 200f
    val fraction = if (isMuted) 0f else (volumePercent / maxVol).coerceIn(0f, 1f)
    val fillColor = if (isMuted) VoltrexColors.Error else VoltrexColors.PrimaryAccent

    Row(
        modifier = modifier
            .height(38.dp)
            .background(VoltrexColors.CardBg, RoundedCornerShape(8.dp))
            .border(
                width = if (isFocused) 2.dp else 1.dp,
                color = if (isFocused) VoltrexColors.PrimaryAccent else VoltrexColors.Border,
                shape = RoundedCornerShape(8.dp),
            )
            .onFocusChanged { isFocused = it.isFocused }
            .focusable()
            .onPreviewKeyEvent { ev ->
                if (ev.nativeKeyEvent.action != KeyEvent.ACTION_DOWN) return@onPreviewKeyEvent false
                when (ev.nativeKeyEvent.keyCode) {
                    KeyEvent.KEYCODE_DPAD_LEFT -> {
                        if (volumePercent > 0) {
                            onInteract()
                            onVolumeChange((volumePercent - 10).coerceAtLeast(0))
                            true
                        } else {
                            false
                        }
                    }
                    KeyEvent.KEYCODE_DPAD_RIGHT -> {
                        if (volumePercent < 200) {
                            onInteract()
                            onVolumeChange((volumePercent + 10).coerceAtMost(200))
                            true
                        } else {
                            false
                        }
                    }
                    else -> false
                }
            }
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier
                .width(120.dp)
                .height(20.dp)
                .pointerInput(Unit) {
                    detectTapGestures { offset ->
                        onInteract()
                        val pct = ((offset.x / size.width.toFloat()).coerceIn(0f, 1f) * 200f).toInt()
                        val snapped = ((pct + 5) / 10) * 10
                        onVolumeChange(snapped.coerceIn(0, 200))
                    }
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(5.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(VoltrexColors.MainBg),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth(fraction)
                    .height(5.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(fillColor),
            )
            Box(
                modifier = Modifier
                    .offset(x = (108.dp * fraction))
                    .size(12.dp)
                    .clip(CircleShape)
                    .background(VoltrexColors.TextPrimary),
            )
        }

        Text(
            text = if (isMuted) "Muted" else "$volumePercent%",
            color = if (isFocused) VoltrexColors.PrimaryAccent else VoltrexColors.TextSecondary,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
fun VoltrexSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    var isEditing by remember { mutableStateOf(false) }
    val wrapperFocus = remember { FocusRequester() }
    val inputFocus = remember { FocusRequester() }
    val keyboardController = LocalSoftwareKeyboardController.current

    fun stopEditing() {
        isEditing = false
        keyboardController?.hide()
        wrapperFocus.requestFocus()
    }

    BackHandler(enabled = isEditing) {
        stopEditing()
    }

    LaunchedEffect(isEditing) {
        if (isEditing) {
            inputFocus.requestFocus()
            keyboardController?.show()
        }
    }

    if (!isEditing) {
        Surface(
            onClick = { isEditing = true },
            scale = ClickableSurfaceDefaults.scale(focusedScale = 1.0f),
            shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(8.dp)),
            colors = ClickableSurfaceDefaults.colors(
                containerColor = VoltrexColors.CardBg,
                focusedContainerColor = VoltrexColors.HoverBg,
            ),
            border = ClickableSurfaceDefaults.border(
                border = Border(BorderStroke(1.dp, VoltrexColors.Border)),
                focusedBorder = Border(BorderStroke(2.dp, VoltrexColors.PrimaryAccent)),
            ),
            modifier = modifier
                .height(38.dp)
                .focusRequester(wrapperFocus),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(
                    text = if (value.isEmpty()) placeholder else value,
                    color = if (value.isEmpty()) VoltrexColors.TextSecondary else VoltrexColors.TextPrimary,
                    fontSize = 13.sp,
                    maxLines = 1,
                )
            }
        }
    } else {
        var hadInputFocus by remember { mutableStateOf(false) }

        Row(
            modifier = modifier
                .height(38.dp)
                .background(VoltrexColors.CardBg, RoundedCornerShape(8.dp))
                .border(2.dp, VoltrexColors.PrimaryAccent, RoundedCornerShape(8.dp))
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (value.isEmpty()) {
                    Text(
                        text = placeholder,
                        color = VoltrexColors.TextSecondary,
                        fontSize = 13.sp,
                    )
                }
                BasicTextField(
                    value = value,
                    onValueChange = onValueChange,
                    singleLine = true,
                    textStyle = TextStyle(
                        color = VoltrexColors.TextPrimary,
                        fontSize = 13.sp,
                    ),
                    cursorBrush = SolidColor(VoltrexColors.PrimaryAccent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { stopEditing() }),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(inputFocus)
                        .focusProperties { canFocus = isEditing }
                        .onFocusChanged { state ->
                            if (state.isFocused) {
                                hadInputFocus = true
                            } else if (hadInputFocus && isEditing) {
                                isEditing = false
                                keyboardController?.hide()
                            }
                        },
                )
            }
        }
    }
}

@Composable
fun VoltrexLanguagePickerDialog(
    languages: List<String>,
    selectedLang: String?,
    onSelect: (String?) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        val firstFocus = remember { FocusRequester() }
        LaunchedEffect(Unit) { firstFocus.requestFocus() }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.78f)),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth(0.64f)
                    .fillMaxHeight(0.72f)
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(14.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(14.dp))
                    .padding(20.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "Select Language",
                        color = VoltrexColors.TextPrimary,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    VoltrexIconButton(
                        kind = VoltrexIconKind.CLOSE,
                        tint = VoltrexColors.Error,
                        onClick = onDismiss,
                    )
                }
                Spacer(Modifier.height(14.dp))
                LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 110.dp),
                    contentPadding = PaddingValues(4.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    item {
                        VoltrexButton(
                            text = "All Lang",
                            active = selectedLang == null,
                            modifier = Modifier
                                .fillMaxWidth()
                                .focusRequester(firstFocus),
                            onClick = {
                                onSelect(null)
                                onDismiss()
                            },
                        )
                    }
                    items(languages) { lang ->
                        VoltrexButton(
                            text = lang.uppercase(),
                            active = selectedLang == lang,
                            modifier = Modifier.fillMaxWidth(),
                            onClick = {
                                onSelect(lang)
                                onDismiss()
                            },
                        )
                    }
                }
            }
        }
    }
}
