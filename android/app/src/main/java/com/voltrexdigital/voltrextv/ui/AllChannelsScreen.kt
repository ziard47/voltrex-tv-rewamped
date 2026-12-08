package com.voltrexdigital.voltrextv.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.tv.material3.Border
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import com.voltrexdigital.voltrextv.core.AvailabilityState
import com.voltrexdigital.voltrextv.core.ChannelDto
import com.voltrexdigital.voltrextv.core.VoltrexCoreBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val PAGE_SIZE = 60

private data class GenreOption(val slug: String, val label: String)

private val TV_GARDEN_GENRES = listOf(
    GenreOption("top-news", "Top News"),
    GenreOption("news", "News"),
    GenreOption("music", "Music"),
    GenreOption("sports", "Sports"),
    GenreOption("auto", "Auto"),
    GenreOption("animation", "Animation"),
    GenreOption("business", "Business"),
    GenreOption("classic", "Classic"),
    GenreOption("comedy", "Comedy"),
    GenreOption("cooking", "Cooking"),
    GenreOption("culture", "Culture"),
    GenreOption("documentary", "Documentary"),
    GenreOption("education", "Education"),
    GenreOption("entertainment", "Entertainment"),
    GenreOption("family", "Family"),
    GenreOption("general", "General"),
    GenreOption("kids", "Kids"),
    GenreOption("legislative", "Legislative"),
    GenreOption("lifestyle", "Lifestyle"),
    GenreOption("movies", "Movies"),
    GenreOption("outdoor", "Outdoor"),
    GenreOption("public", "Public"),
    GenreOption("relax", "Relax"),
    GenreOption("religious", "Religious"),
    GenreOption("science", "Science"),
    GenreOption("series", "Series"),
    GenreOption("shop", "Shop"),
    GenreOption("show", "Show"),
    GenreOption("travel", "Travel"),
    GenreOption("weather", "Weather"),
)

@Composable
fun AllChannelsScreen(
    allChannels: List<ChannelDto>,
    isLoading: Boolean,
    error: String?,
    favIds: Set<String>,
    availMap: Map<String, AvailabilityState>,
    searchQuery: String,
    onSearchQueryChange: (String) -> Unit,
    selectedLang: String?,
    onSelectedLangChange: (String?) -> Unit,
    selectedGenre: String?,
    onSelectedGenreChange: (String?) -> Unit,
    genreCache: Map<String, List<ChannelDto>>,
    onGenreCacheUpdate: (String, List<ChannelDto>) -> Unit,
    visibleLimit: Int,
    onVisibleLimitChange: (Int) -> Unit,
    onChannelClick: (ChannelDto) -> Unit,
    onToggleFavourite: (ChannelDto) -> Unit,
    onBack: () -> Unit,
) {
    BackHandler(onBack = onBack)

    val scope = rememberCoroutineScope()
    var genreLoading by remember { mutableStateOf(false) }
    var genreError by remember { mutableStateOf<String?>(null) }
    var showGenrePicker by remember { mutableStateOf(false) }
    var showLangPicker by remember { mutableStateOf(false) }

    fun selectGenre(slug: String?) {
        onSelectedGenreChange(slug)
        onSelectedLangChange(null)
        onVisibleLimitChange(PAGE_SIZE)
        genreError = null
        if (slug != null && !genreCache.containsKey(slug)) {
            genreLoading = true
            scope.launch {
                val res = withContext(Dispatchers.IO) {
                    VoltrexCoreBridge.fetchChannelsByCategory(slug)
                }
                if (res.items.isNotEmpty()) {
                    onGenreCacheUpdate(slug, res.items)
                }
                genreError = res.error
                genreLoading = false
            }
        }
    }

    val activeSourceChannels = remember(selectedGenre, genreCache, allChannels) {
        val slug = selectedGenre
        if (slug == null) {
            allChannels
        } else {
            genreCache[slug] ?: emptyList()
        }
    }

    val availableLanguages = remember(activeSourceChannels) {
        activeSourceChannels.flatMap { it.languages }.distinct().sorted()
    }

    val filtered = remember(activeSourceChannels, searchQuery, selectedLang) {
        val q = searchQuery.trim()
        activeSourceChannels.filter { ch ->
            val matchLang = selectedLang == null || ch.languages.contains(selectedLang)
            val matchQuery = q.isEmpty() ||
                ch.name.contains(q, ignoreCase = true) ||
                ch.countryCode.contains(q, ignoreCase = true) ||
                ch.categoryOrLang.contains(q, ignoreCase = true)
            matchLang && matchQuery
        }
    }

    val pagedChannels = remember(filtered, visibleLimit) {
        filtered.take(visibleLimit)
    }
    val hasMore = visibleLimit < filtered.size

    val gridState = rememberLazyGridState()
    val shouldLoadMore by remember(hasMore, pagedChannels.size) {
        derivedStateOf {
            if (!hasMore) return@derivedStateOf false
            val lastVisible = gridState.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            lastVisible >= (pagedChannels.size - 9).coerceAtLeast(0)
        }
    }

    LaunchedEffect(shouldLoadMore) {
        if (shouldLoadMore) {
            onVisibleLimitChange((visibleLimit + PAGE_SIZE).coerceAtMost(filtered.size))
        }
    }

    val genreLabel = remember(selectedGenre) {
        TV_GARDEN_GENRES.firstOrNull { it.slug == selectedGenre }?.label ?: "All Genres"
    }
    val langLabel = remember(selectedLang) {
        selectedLang?.uppercase() ?: "All Lang"
    }

    Box(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(VoltrexColors.MainBg)
                .padding(14.dp),
        ) {
            // Single clean top bar: Back + Title + Search + Genre Pill + Lang Pill + Count
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                VoltrexIconButton(
                    kind = VoltrexIconKind.BACK,
                    onClick = onBack,
                )
                Text(
                    text = "All Channels",
                    color = VoltrexColors.TextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                VoltrexSearchField(
                    value = searchQuery,
                    onValueChange = {
                        onSearchQueryChange(it)
                        onVisibleLimitChange(PAGE_SIZE)
                    },
                    placeholder = "Search channels...",
                    modifier = Modifier.weight(1f),
                )
                if (searchQuery.isNotEmpty()) {
                    VoltrexIconButton(
                        kind = VoltrexIconKind.CLEAR,
                        onClick = {
                            onSearchQueryChange("")
                            onVisibleLimitChange(PAGE_SIZE)
                        },
                    )
                }
                VoltrexButton(
                    text = "$genreLabel ▾",
                    active = selectedGenre != null,
                    onClick = { showGenrePicker = true },
                    fontSizeSp = 12,
                )
                if (availableLanguages.isNotEmpty() || selectedLang != null) {
                    VoltrexButton(
                        text = "$langLabel ▾",
                        active = selectedLang != null,
                        onClick = { showLangPicker = true },
                        fontSizeSp = 12,
                    )
                }
                Text(
                    text = "${pagedChannels.size}/${filtered.size}",
                    color = VoltrexColors.TextSecondary,
                    fontSize = 12.sp,
                )
            }

            Spacer(Modifier.height(10.dp))

            // Spacious Channel Grid
            val activeLoading = (selectedGenre == null && isLoading && allChannels.isEmpty()) ||
                (selectedGenre != null && genreLoading && activeSourceChannels.isEmpty())
            val activeError = if (selectedGenre == null) error else genreError

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                when {
                    activeLoading -> {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Text(
                                text = "Loading channels...",
                                color = VoltrexColors.TextSecondary,
                                fontSize = 15.sp,
                            )
                        }
                    }
                    activeError != null && activeSourceChannels.isEmpty() -> {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Text(
                                text = "Failed to load channels: $activeError",
                                color = VoltrexColors.Error,
                                fontSize = 14.sp,
                            )
                        }
                    }
                    pagedChannels.isEmpty() -> {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Text(
                                text = "No channels match your filters.",
                                color = VoltrexColors.TextSecondary,
                                fontSize = 14.sp,
                            )
                        }
                    }
                    else -> {
                        LazyVerticalGrid(
                            state = gridState,
                            columns = GridCells.Adaptive(minSize = 240.dp),
                            contentPadding = PaddingValues(4.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            items(pagedChannels, key = { it.id }) { ch ->
                                val avail = availMap[ch.id]
                                val initials = remember(ch.name) {
                                    ch.name.split(" ")
                                        .filter { it.isNotEmpty() }
                                        .take(2)
                                        .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                                        .joinToString("")
                                        .ifEmpty { "TV" }
                                }
                                Surface(
                                    onClick = { onChannelClick(ch) },
                                    onLongClick = { onToggleFavourite(ch) },
                                    scale = ClickableSurfaceDefaults.scale(focusedScale = 1.0f),
                                    shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(10.dp)),
                                    colors = ClickableSurfaceDefaults.colors(
                                        containerColor = VoltrexColors.CardBg,
                                        focusedContainerColor = VoltrexColors.SelectedBg,
                                    ),
                                    border = ClickableSurfaceDefaults.border(
                                        focusedBorder = Border(
                                            BorderStroke(2.dp, VoltrexColors.PrimaryAccent)
                                        ),
                                    ),
                                ) {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(34.dp)
                                                .clip(RoundedCornerShape(7.dp))
                                                .background(VoltrexColors.MainBg),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Text(
                                                text = initials,
                                                color = VoltrexColors.PrimaryAccent,
                                                fontSize = 11.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                        Spacer(Modifier.width(10.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = ch.name,
                                                color = VoltrexColors.TextPrimary,
                                                fontSize = 14.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                text = "${ch.countryCode} · ${ch.categoryOrLang}",
                                                color = VoltrexColors.TextSecondary,
                                                fontSize = 12.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            if (avail == AvailabilityState.LIVE || avail == AvailabilityState.DOWN) {
                                                val col = if (avail == AvailabilityState.LIVE) {
                                                    VoltrexColors.PrimaryAccent
                                                } else {
                                                    VoltrexColors.Error
                                                }
                                                val lbl = if (avail == AvailabilityState.LIVE) "LIVE" else "DOWN"
                                                Text(
                                                    text = "● $lbl",
                                                    color = col,
                                                    fontSize = 10.sp,
                                                    fontWeight = FontWeight.Bold,
                                                )
                                            }
                                            if (favIds.contains(ch.id)) {
                                                Text(
                                                    text = "★",
                                                    color = VoltrexColors.Favourite,
                                                    fontSize = 14.sp,
                                                )
                                            }
                                        }
                                    }
                                }
                            }

                            if (hasMore) {
                                item(span = { GridItemSpan(maxLineSpan) }) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(vertical = 10.dp),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = "Loading more channels...",
                                            color = VoltrexColors.TextSecondary,
                                            fontSize = 12.sp,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Genre Picker Dialog
        if (showGenrePicker) {
            Dialog(
                onDismissRequest = { showGenrePicker = false },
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
                            .fillMaxWidth(0.72f)
                            .fillMaxHeight(0.78f)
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
                                text = "Select Genre",
                                color = VoltrexColors.TextPrimary,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            VoltrexIconButton(
                                kind = VoltrexIconKind.CLOSE,
                                tint = VoltrexColors.Error,
                                onClick = { showGenrePicker = false },
                            )
                        }
                        Spacer(Modifier.height(14.dp))
                        LazyVerticalGrid(
                            columns = GridCells.Adaptive(minSize = 150.dp),
                            contentPadding = PaddingValues(4.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            item {
                                VoltrexButton(
                                    text = "All Genres",
                                    active = selectedGenre == null,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .focusRequester(firstFocus),
                                    onClick = {
                                        selectGenre(null)
                                        showGenrePicker = false
                                    },
                                )
                            }
                            items(TV_GARDEN_GENRES, key = { it.slug }) { genre ->
                                VoltrexButton(
                                    text = genre.label,
                                    active = selectedGenre == genre.slug,
                                    modifier = Modifier.fillMaxWidth(),
                                    onClick = {
                                        selectGenre(genre.slug)
                                        showGenrePicker = false
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }

        // Language Picker Dialog
        if (showLangPicker) {
            VoltrexLanguagePickerDialog(
                languages = availableLanguages,
                selectedLang = selectedLang,
                onSelect = { lang ->
                    onSelectedLangChange(lang)
                    onVisibleLimitChange(PAGE_SIZE)
                },
                onDismiss = { showLangPicker = false },
            )
        }
    }
}
