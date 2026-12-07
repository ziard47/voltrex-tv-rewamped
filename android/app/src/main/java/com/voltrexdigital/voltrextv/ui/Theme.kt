package com.voltrexdigital.voltrextv.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Border
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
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

@Composable
fun VoltrexSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    var isFocused by remember { mutableStateOf(false) }
    val borderColor = if (isFocused) VoltrexColors.PrimaryAccent else VoltrexColors.Border
    val borderWidth = if (isFocused) 1.5.dp else 1.dp

    Row(
        modifier = modifier
            .height(38.dp)
            .background(VoltrexColors.CardBg, RoundedCornerShape(8.dp))
            .border(borderWidth, borderColor, RoundedCornerShape(8.dp))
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
                keyboardActions = KeyboardActions(onSearch = {}),
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { isFocused = it.isFocused },
            )
        }
    }
}
