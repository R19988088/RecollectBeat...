package io.recollectbeat.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SelectScrollbarTest {

    @Test
    fun geometry_maps_items_to_columns_and_clamps_the_first_column() {
        val middle = scrollbarGeometry(itemCount = 10, rows = 3, firstVisibleItemIndex = 6, visibleItemCount = 6)
        assertEquals(4, middle.totalColumns)
        assertEquals(2, middle.visibleColumns)
        assertEquals(2, middle.firstColumn)
        assertEquals(2, middle.maxFirstColumn)

        val clamped = scrollbarGeometry(itemCount = 10, rows = 3, firstVisibleItemIndex = 9, visibleItemCount = 5)
        assertEquals(2, clamped.firstColumn)
    }

    @Test
    fun geometry_handles_an_empty_grid_and_a_single_column() {
        val empty = scrollbarGeometry(itemCount = 0, rows = 4, firstVisibleItemIndex = 0, visibleItemCount = 0)
        assertEquals(1, empty.totalColumns)
        assertEquals(1, empty.visibleColumns)
        assertEquals(0, empty.maxFirstColumn)

        val single = scrollbarGeometry(itemCount = 3, rows = 4, firstVisibleItemIndex = 0, visibleItemCount = 3)
        assertEquals(1, single.totalColumns)
        assertEquals(0, single.maxFirstColumn)
    }

    @Test
    fun target_index_follows_the_pointer_fraction_within_bounds() {
        val geometry = ScrollbarGeometry(totalColumns = 5, visibleColumns = 2, firstColumn = 0)
        assertEquals(0, scrollbarTargetIndex(geometry, 0f, rows = 3, itemCount = 10))
        assertEquals(3, scrollbarTargetIndex(geometry, 1f / 3f, rows = 3, itemCount = 10))
        assertEquals(9, scrollbarTargetIndex(geometry, 1f, rows = 3, itemCount = 10))
        assertEquals(0, scrollbarTargetIndex(geometry, -1f, rows = 3, itemCount = 10))

        // A trailing partial column clamps to the last item; an empty grid is a no-op.
        assertEquals(4, scrollbarTargetIndex(ScrollbarGeometry(5, 2, 0), 1f, rows = 3, itemCount = 5))
        assertEquals(0, scrollbarTargetIndex(geometry, 0.5f, rows = 3, itemCount = 0))
    }

    @Test
    fun select_state_defaults_to_the_whole_library() {
        assertTrue(SelectUiState().allLibrary)
    }
}
