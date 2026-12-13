//! The members of the bound interfaces, called by the generated glue
//! with converted arguments.

pub(crate) mod abort_controller;
pub(crate) mod abort_signal;
pub(crate) mod attr;
pub(crate) mod attributes;
mod attributes_ns;
pub(crate) use attributes_ns::validate_and_extract;
pub(crate) mod blob;
pub(crate) mod character_data;
pub(crate) mod collections;
pub(crate) mod css_style_declaration;
pub(crate) mod crypto;
pub(crate) mod custom_event;
pub(crate) mod document;
pub(crate) mod document_type;
pub(crate) mod document_fragment;
pub(crate) mod document_state;
pub(crate) mod dom_implementation;
pub(crate) mod dom_exception;
pub(crate) mod dom_string_map;
pub(crate) mod dom_token_list;
pub(crate) mod error_event;
pub(crate) mod element;
mod element_geometry;
pub(crate) mod event;
pub(crate) mod event_target;
pub(crate) mod headers;
pub(crate) mod history;
pub(crate) mod html_element;
pub(crate) mod intersection_observer;
mod html_elements;
pub(crate) mod html_script_element;
pub(crate) mod location;
mod markup;
pub(crate) use markup::mark_started;
pub(crate) mod media_query_list;
pub(crate) mod media_query_list_event;
pub(crate) mod message_event;
pub(crate) mod mutation_observer;
pub(crate) mod mutation_record;
pub(crate) mod named_node_map;
pub(crate) mod navigator;
pub(crate) mod node;
mod node_clone;
mod node_order;
pub(crate) mod parent;
pub(crate) mod performance;
pub(crate) mod performance_entry;
pub(crate) mod performance_measure;
pub(crate) mod performance_observer;
pub(crate) mod processing_instruction;
pub(crate) mod progress_event;
pub(crate) mod request;
pub(crate) mod resize_observer;
pub(crate) mod response;
pub(crate) mod screen;
pub(crate) mod storage;
mod style_sheets;
pub(crate) use style_sheets::{css_rule, css_rule_list, css_style_rule, css_style_sheet, media_list, style_sheet, style_sheet_list};
mod streams;
mod text_content;
pub(crate) use streams::{readable_stream, readable_stream_default_controller, readable_stream_default_reader};
pub(crate) mod reflect;
pub(crate) mod rects;
pub(crate) mod text_decoder;
pub(crate) mod text_encoder;
pub(crate) mod url;
pub(crate) mod url_search_params;
pub(crate) mod worker;
mod writable_streams;
pub(crate) use writable_streams::{writable_stream, writable_stream_default_controller, writable_stream_default_writer};
pub(crate) mod xml_http_request;
mod xml_http_request_body;
pub(crate) mod xml_http_request_event_target;

pub(crate) use html_element::body as html_body_element;
pub(crate) use html_elements::{anchor as html_anchor_element, iframe as html_iframe_element, image as html_image_element};
pub(crate) use html_elements::link as html_link_element;

pub(crate) mod text {
    pub(crate) use super::character_data::{new_text as constructor, split_text, whole_text};
}

pub(crate) mod html_style_element {
    pub(crate) use super::style_sheets::sheet;
}

pub(crate) mod node_list {
    pub(crate) use super::collections::{item, length};
}

pub(crate) mod html_collection {
    pub(crate) use super::collections::{item, length, named_item, supported_names};
}

pub(crate) mod performance_mark {
    pub(crate) use super::performance::new_mark as constructor;
    pub(crate) use super::performance_entry::detail;
}

pub(crate) mod comment {
    pub(crate) use super::character_data::new_comment as constructor;
}

pub(crate) mod dom_rect_read_only {
    pub(crate) use super::rects::{bottom, constructor, height, left, right, to_json, top, width, x, y};
}

pub(crate) mod dom_rect {
    pub(crate) use super::rects::{height, new_writable as constructor, set_height, set_width, set_x, set_y, width, x, y};
}

pub(crate) mod dom_rect_list {
    pub(crate) use super::rects::{item, length};
}

pub(crate) mod intersection_observer_entry {
    pub(crate) use super::intersection_observer::{
        bounding_client_rect, intersection_ratio, intersection_rect, is_intersecting, is_visible, root_bounds, target, time,
    };
}

pub(crate) mod resize_observer_entry {
    pub(crate) use super::resize_observer::{border_box_size, content_box_size, content_rect, device_pixel_content_box_size, target};
}

pub(crate) mod resize_observer_size {
    pub(crate) use super::resize_observer::{block_size, inline_size};
}
