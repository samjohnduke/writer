//! Styled button helpers for the Writer app
//! 
//! This module provides helper functions to create buttons with dark theme styling
//! that matches the app's design.
//! 
//! # Usage
//! 
//! For buttons in render methods (most common case):
//! ```rust
//! use app::styled_button;
//! 
//! styled_button::styled_button_simple("btn_id")
//!     .label("Click me")
//!     .on_click(|_, _, cx| { /* ... */ })
//! ```
//! 
//! For full customization with custom colors (requires App context):
//! ```rust
//! // In app.run closure where you have &App:
//! styled_button::primary_button("btn_id", cx)
//!     .label("Primary Action")
//!     .on_click(|_, _, cx| { /* ... */ })
//! ```

use gpui::*;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};

/// Creates a custom button variant with dark theme styling
/// Requires access to App context (typically from app.run closure or window context)
pub fn dark_button_variant(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(0x2d2d2d).into())           // Dark gray background
        .foreground(rgb(0xcccccc).into())      // Light gray text
        .border(rgb(0x444444).into())          // Subtle border
        .hover(rgb(0x3a3a3a).into())           // Slightly lighter on hover
        .active(rgb(0x333333).into())          // Darker when active
}

/// Creates a custom button variant for primary actions
pub fn primary_button_variant(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(0x007acc).into())           // Blue accent (matches status bar)
        .foreground(rgb(0xffffff).into())      // White text
        .border(rgb(0x0098ff).into())          // Slightly lighter blue border
        .hover(rgb(0x0098ff).into())           // Lighter blue on hover
        .active(rgb(0x0066aa).into())           // Darker blue when active
}

/// Creates a custom button variant for text buttons (minimal styling)
pub fn text_button_variant(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(0x00000000).into())         // Transparent background
        .foreground(rgb(0xcccccc).into())      // Light gray text
        .border(rgb(0x00000000).into())        // No border
        .hover(rgb(0x2a2a2a).into())           // Subtle background on hover
        .active(rgb(0x333333).into())          // Slightly darker when active
}

/// Creates a custom button variant for icon buttons
pub fn icon_button_variant(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(0x00000000).into())         // Transparent background
        .foreground(rgb(0xcccccc).into())      // Light gray text
        .border(rgb(0x00000000).into())        // No border
        .hover(rgb(0x2a2a2a).into())           // Subtle background on hover
        .active(rgb(0x333333).into())          // Slightly darker when active
}

/// Helper function to create a styled button with dark theme
/// Usage: styled_button("btn_id", cx).label("Click me").on_click(...)
/// Note: cx must be &App (typically available in app.run closure or window context)
pub fn styled_button(id: impl Into<ElementId>, cx: &App) -> Button {
    Button::new(id)
        .custom(dark_button_variant(cx))
}

/// Helper function to create a primary button with accent color
pub fn primary_button(id: impl Into<ElementId>, cx: &App) -> Button {
    Button::new(id)
        .custom(primary_button_variant(cx))
}

/// Helper function to create a text button (minimal styling)
pub fn text_button(id: impl Into<ElementId>, cx: &App) -> Button {
    Button::new(id)
        .custom(text_button_variant(cx))
}

/// Helper function to create an icon button
pub fn icon_button(id: impl Into<ElementId>, cx: &App) -> Button {
    Button::new(id)
        .custom(icon_button_variant(cx))
}

/// Convenience function that uses built-in variants for buttons that work in render methods
/// This uses the built-in .primary() variant which should have better default styling
/// For full customization, use the functions above with App context
pub fn styled_button_simple(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .primary()  // Use primary variant which typically has better styling
}

/// Convenience function for text buttons using built-in variant
pub fn text_button_simple(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .text()  // Use text variant for minimal styling
}

/// Convenience function for icon buttons using built-in variant
pub fn icon_button_simple(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .text()  // Use text variant for icon buttons (minimal styling, transparent background)
}

