// SPDX-License-Identifier: LGPL-3.0-or-later
//! Embedded component icon resources
//! (`ComponentConverter.appendIcon` resource lookup):
//! verbatim copies of the upstream `flash/xfl/icons/*.bin`
//! files (FFDec d0399e26), embedded via `include_bytes!`.

/// Icon bytes by resource path (`icons/<Name>.bin`).
#[must_use]
pub fn icon_bytes(resource: &str) -> Option<&'static [u8]> {
    Some(match resource {
        "icons/BackButton.bin" => include_bytes!("resources/icons/BackButton.bin"),
        "icons/BufferingBar.bin" => include_bytes!("resources/icons/BufferingBar.bin"),
        "icons/Button.bin" => include_bytes!("resources/icons/Button.bin"),
        "icons/CaptionButton.bin" => include_bytes!("resources/icons/CaptionButton.bin"),
        "icons/CheckBox.bin" => include_bytes!("resources/icons/CheckBox.bin"),
        "icons/ColorPicker.bin" => include_bytes!("resources/icons/ColorPicker.bin"),
        "icons/ComboBox.bin" => include_bytes!("resources/icons/ComboBox.bin"),
        "icons/DataGrid.bin" => include_bytes!("resources/icons/DataGrid.bin"),
        "icons/FLVPlayback.bin" => include_bytes!("resources/icons/FLVPlayback.bin"),
        "icons/FLVPlaybackCaptioning.bin" => {
            include_bytes!("resources/icons/FLVPlaybackCaptioning.bin")
        }
        "icons/FLVPlayback_2_5.bin" => include_bytes!("resources/icons/FLVPlayback_2_5.bin"),
        "icons/ForwardButton.bin" => include_bytes!("resources/icons/ForwardButton.bin"),
        "icons/FullScreenButton.bin" => include_bytes!("resources/icons/FullScreenButton.bin"),
        "icons/Label.bin" => include_bytes!("resources/icons/Label.bin"),
        "icons/List.bin" => include_bytes!("resources/icons/List.bin"),
        "icons/MuteButton.bin" => include_bytes!("resources/icons/MuteButton.bin"),
        "icons/NumericStepper.bin" => include_bytes!("resources/icons/NumericStepper.bin"),
        "icons/PauseButton.bin" => include_bytes!("resources/icons/PauseButton.bin"),
        "icons/PlayButton.bin" => include_bytes!("resources/icons/PlayButton.bin"),
        "icons/PlayPauseButton.bin" => include_bytes!("resources/icons/PlayPauseButton.bin"),
        "icons/ProgressBar.bin" => include_bytes!("resources/icons/ProgressBar.bin"),
        "icons/RadioButton.bin" => include_bytes!("resources/icons/RadioButton.bin"),
        "icons/SeekBar.bin" => include_bytes!("resources/icons/SeekBar.bin"),
        "icons/Slider.bin" => include_bytes!("resources/icons/Slider.bin"),
        "icons/StopButton.bin" => include_bytes!("resources/icons/StopButton.bin"),
        "icons/TextArea.bin" => include_bytes!("resources/icons/TextArea.bin"),
        "icons/TextInput.bin" => include_bytes!("resources/icons/TextInput.bin"),
        "icons/TileList.bin" => include_bytes!("resources/icons/TileList.bin"),
        "icons/UILoader.bin" => include_bytes!("resources/icons/UILoader.bin"),
        "icons/UIScrollBar.bin" => include_bytes!("resources/icons/UIScrollBar.bin"),
        "icons/VolumeBar.bin" => include_bytes!("resources/icons/VolumeBar.bin"),
        "icons/as2_accordion.bin" => include_bytes!("resources/icons/as2_accordion.bin"),
        "icons/as2_alert.bin" => include_bytes!("resources/icons/as2_alert.bin"),
        "icons/as2_backbutton.bin" => include_bytes!("resources/icons/as2_backbutton.bin"),
        "icons/as2_bufferingbar.bin" => include_bytes!("resources/icons/as2_bufferingbar.bin"),
        "icons/as2_button.bin" => include_bytes!("resources/icons/as2_button.bin"),
        "icons/as2_checkbox.bin" => include_bytes!("resources/icons/as2_checkbox.bin"),
        "icons/as2_combobox.bin" => include_bytes!("resources/icons/as2_combobox.bin"),
        "icons/as2_datagrid.bin" => include_bytes!("resources/icons/as2_datagrid.bin"),
        "icons/as2_datechooser.bin" => include_bytes!("resources/icons/as2_datechooser.bin"),
        "icons/as2_datefield.bin" => include_bytes!("resources/icons/as2_datefield.bin"),
        "icons/as2_flvplayback.bin" => include_bytes!("resources/icons/as2_flvplayback.bin"),
        "icons/as2_forwardbutton.bin" => include_bytes!("resources/icons/as2_forwardbutton.bin"),
        "icons/as2_label.bin" => include_bytes!("resources/icons/as2_label.bin"),
        "icons/as2_list.bin" => include_bytes!("resources/icons/as2_list.bin"),
        "icons/as2_loader.bin" => include_bytes!("resources/icons/as2_loader.bin"),
        "icons/as2_mediacontroller.bin" => {
            include_bytes!("resources/icons/as2_mediacontroller.bin")
        }
        "icons/as2_mediadisplay.bin" => include_bytes!("resources/icons/as2_mediadisplay.bin"),
        "icons/as2_mediaplayback.bin" => include_bytes!("resources/icons/as2_mediaplayback.bin"),
        "icons/as2_menu.bin" => include_bytes!("resources/icons/as2_menu.bin"),
        "icons/as2_menubar.bin" => include_bytes!("resources/icons/as2_menubar.bin"),
        "icons/as2_mutebutton.bin" => include_bytes!("resources/icons/as2_mutebutton.bin"),
        "icons/as2_numericstepper.bin" => include_bytes!("resources/icons/as2_numericstepper.bin"),
        "icons/as2_pausebutton.bin" => include_bytes!("resources/icons/as2_pausebutton.bin"),
        "icons/as2_playbutton.bin" => include_bytes!("resources/icons/as2_playbutton.bin"),
        "icons/as2_playpausebutton.bin" => {
            include_bytes!("resources/icons/as2_playpausebutton.bin")
        }
        "icons/as2_progressbar.bin" => include_bytes!("resources/icons/as2_progressbar.bin"),
        "icons/as2_radiobutton.bin" => include_bytes!("resources/icons/as2_radiobutton.bin"),
        "icons/as2_scrollpane.bin" => include_bytes!("resources/icons/as2_scrollpane.bin"),
        "icons/as2_seekbar.bin" => include_bytes!("resources/icons/as2_seekbar.bin"),
        "icons/as2_stopbutton.bin" => include_bytes!("resources/icons/as2_stopbutton.bin"),
        "icons/as2_textarea.bin" => include_bytes!("resources/icons/as2_textarea.bin"),
        "icons/as2_textinput.bin" => include_bytes!("resources/icons/as2_textinput.bin"),
        "icons/as2_tree.bin" => include_bytes!("resources/icons/as2_tree.bin"),
        "icons/as2_uiscrollbar.bin" => include_bytes!("resources/icons/as2_uiscrollbar.bin"),
        "icons/as2_volumebar.bin" => include_bytes!("resources/icons/as2_volumebar.bin"),
        "icons/as2_window.bin" => include_bytes!("resources/icons/as2_window.bin"),
        _ => return None,
    })
}
