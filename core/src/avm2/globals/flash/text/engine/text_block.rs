use crate::avm2::Avm2;
use crate::avm2::Avm2StrRepresentable;
use crate::avm2::activation::Activation;
use crate::avm2::error::{Error, Error2004Type, make_error_2004, make_error_2008, make_error_2175};
use crate::avm2::function::FunctionArgs;
use crate::avm2::globals::flash::display::display_object::initialize_for_allocator;
use crate::avm2::globals::slots::flash_text_engine_text_justifier as justifier_slots;
use crate::avm2::object::{ContentElementObject, ElementData, TObject, VectorObject};
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2_stub_setter;
use crate::display_object::{DisplayObject, EditText, TDisplayObject, TextLine};
use crate::font::FontType;
use crate::fte::{
    FontLookupValue, TextBaselineValue, TextLineCreationResultValue, TextLineValidity,
    TextRotationValue,
};
use crate::html::{FormatSpans, LayoutParams, TextFormat, TextSpan, lower_from_text_spans};
use crate::string::{WStr, WString};
use swf::Twips;

pub use crate::avm2::object::text_block_allocator;

pub fn get_apply_non_linear_font_scaling<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.apply_non_linear_font_scaling().into())
}

pub fn set_apply_non_linear_font_scaling<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    avm2_stub_setter!(
        activation,
        "flash.text.engine.TextBlock",
        "applyNonLinearFontScaling"
    );

    this.set_apply_non_linear_font_scaling(args.get_bool(0));

    Ok(Value::Undefined)
}

pub fn get_baseline_font_description<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this
        .baseline_font_description()
        .map(Value::from)
        .unwrap_or(Value::Null))
}

pub fn set_baseline_font_description<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    avm2_stub_setter!(
        activation,
        "flash.text.engine.TextBlock",
        "baselineFontDescription"
    );

    let value = args
        .try_get_object(0)
        .map(|v| v.as_font_description_object().unwrap());

    this.set_baseline_font_description(value, activation.gc());

    Ok(Value::Undefined)
}

pub fn get_baseline_font_size<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.baseline_font_size().into())
}

pub fn set_baseline_font_size<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    let value = args.get_f64(0);
    if value < 0.0 {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    avm2_stub_setter!(
        activation,
        "flash.text.engine.TextBlock",
        "baselineFontSize"
    );

    this.set_baseline_font_size(value);

    Ok(Value::Undefined)
}

pub fn get_baseline_zero<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.baseline_zero().as_avm2_str(activation).into())
}

pub fn set_baseline_zero<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let value = args.get_string_non_null(activation, 0, "baselineZero")?;
    let value = TextBaselineValue::from_avm2_str(&value)
        .filter(|v| !matches!(v, TextBaselineValue::UseDominantBaseline))
        .ok_or_else(|| make_error_2008(activation, "baselineZero"))?;

    avm2_stub_setter!(activation, "flash.text.engine.TextBlock", "baselineZero");

    this.set_baseline_zero(value);

    Ok(Value::Undefined)
}

pub fn get_bidi_level<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.bidi_level().into())
}

pub fn set_bidi_level<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    let value = args.get_i32(0);
    if value < 0 {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    avm2_stub_setter!(activation, "flash.text.engine.TextBlock", "bidiLevel");

    for line in this.lines() {
        line.set_validity(TextLineValidity::Invalid, activation.gc());
    }

    this.set_bidi_level(value);

    Ok(Value::Undefined)
}

pub fn get_line_rotation<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.line_rotation().as_avm2_str(activation).into())
}

pub fn set_line_rotation<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let value = args.get_string_non_null(activation, 0, "lineRotation")?;
    let value = TextRotationValue::from_avm2_str(&value)
        .filter(|v| !matches!(v, TextRotationValue::Auto))
        .ok_or_else(|| make_error_2008(activation, "lineRotation"))?;

    avm2_stub_setter!(activation, "flash.text.engine.TextBlock", "lineRotation");

    this.set_line_rotation(value);

    Ok(Value::Undefined)
}

pub fn get_tab_stops<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this
        .tab_stops()
        .map(|v| Value::from(VectorObject::from_vector(v.storage().clone(), activation)))
        .unwrap_or(Value::Null))
}

pub fn set_tab_stops<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    let tab_stops = args
        .try_get_object(0)
        .and_then(|v| v.as_vector_object())
        .map(|v| VectorObject::from_vector(v.storage().clone(), activation));

    avm2_stub_setter!(activation, "flash.text.engine.TextBlock", "tabStops");

    this.set_tab_stops(tab_stops, activation.gc());

    Ok(Value::Undefined)
}

pub fn get_text_justifier<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this
        .text_justifier()
        .map(Value::from)
        .unwrap_or(Value::Null))
}

pub fn set_text_justifier<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let justifier = args.get_object(activation, 0, "textJustifier")?;

    avm2_stub_setter!(activation, "flash.text.engine.TextBlock", "textJustifier");

    this.set_text_justifier(justifier, activation.gc());

    Ok(Value::Undefined)
}

pub fn get_content<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this.content().map(Value::from).unwrap_or(Value::Null))
}

pub fn set_content<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let content = args
        .try_get_object(0)
        .map(|v| v.as_content_element_object().unwrap());

    // Flash forbids setting a `TextBlock`'s content to a user-defined subclass
    // of `ContentElement`
    let is_invalid = content.is_some_and(|c| {
        let data = c.element_data();
        matches!(&*data, ElementData::Invalid)
    });
    if is_invalid {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    this.set_content(content, activation.gc());

    Ok(Value::Undefined)
}

pub fn get_text_line_creation_result<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();
    Ok(this
        .text_line_creation_result()
        .map(|v| v.as_avm2_str(activation).into())
        .unwrap_or(Value::Null))
}

pub fn get_first_invalid_line<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let line = this
        .lines()
        .find(|l| !matches!(l.validity(), TextLineValidity::Valid))
        .map(|l| l.object2().expect("Already created"))
        .map(Value::from);

    Ok(line.unwrap_or(Value::Null))
}

pub fn get_first_line<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let line = this
        .first_line()
        .map(|l| l.object2().expect("Already created"))
        .map(Value::from);

    Ok(line.unwrap_or(Value::Null))
}

pub fn get_last_line<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let line = this
        .lines()
        .last()
        .map(|l| l.object2().expect("Already created"))
        .map(Value::from);

    Ok(line.unwrap_or(Value::Null))
}

pub fn release_lines<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_text_block_object().unwrap();

    let line_1 = args
        .get_object(activation, 0, "firstLine")?
        .as_display_object()
        .and_then(|o| o.as_text_line())
        .expect("Guaranteed by AS signature");

    let line_2 = args
        .get_object(activation, 1, "lastLine")?
        .as_display_object()
        .and_then(|o| o.as_text_line())
        .expect("Guaranteed by AS signature");

    // Flash has some unexpected behavior for certain edge cases of this method:

    // 1. Callers can swap the order of parameters to this method without ever
    //    affecting the functionality of the method.
    // 2. If two text lines are in the same text block and are siblings to each
    //    other, this method can still fail with an error if they can't be
    //    reached by iterating forward on the linked list of lines of this text
    //    block. It's possible to enter this scenario by rebreaking a line in
    //    the middle of a block.
    // 3. This method will always throw an error if either line is from a
    //    different text block.

    // The simplest way I could reproduce this behavior was with the following
    // logic:

    // 1. Start iterating over the linked list of lines, starting at
    //    `this.first_line()`.
    // 2. When reaching a line that is either `line_1` or `line_2` for the first
    //    time, record its position in the iterator.
    // 3. When reaching a line that is either `line_1` or `line_2` for the
    //    second time, record its position in the iterator and stop iterating.
    // 4. If either iteration reached the end of the list, return an error, as
    //    that means that one of the lines was not present in the block.
    // 5. Use the two positions to release the lines between `line_1` and
    //    `line_2` in the linked list of lines.

    let matches_either_line =
        |l| DisplayObject::ptr_eq(l, line_1) || DisplayObject::ptr_eq(l, line_2);

    let Some(first_position) = this.lines().position(matches_either_line) else {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    };

    if DisplayObject::ptr_eq(line_1, line_2) {
        // Special case: the two lines are the same. NOTE: We only do this after
        // we ensure that the line is actually reachable from `this.first_line`.
        line_1.release(activation.gc());

        return Ok(Value::Undefined);
    }

    let lines_count = this
        .lines()
        .skip(first_position + 1)
        .position(matches_either_line)
        .map(|p| p + 2);

    let Some(lines_count) = lines_count else {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    };

    let lines_to_remove = this
        .lines()
        .skip(first_position)
        .take(lines_count)
        .collect::<Vec<_>>();

    // `collect` the iterator, as we're modifying the doubly-linked list at the
    // same time as we iterate over it

    for line in lines_to_remove {
        line.release(activation.gc());
    }

    Ok(Value::Undefined)
}

/// Maximum requested line width matching `TextLine.MAX_LINE_WIDTH`.
const MAX_LINE_WIDTH: f64 = 1_000_000.0;

pub fn do_create_text_line<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this_obj = this.as_object().unwrap();
    let block = this_obj.as_text_block_object().unwrap();

    let line_to_use = args
        .try_get_object(0)
        .and_then(|o| o.as_display_object())
        .and_then(|o| o.as_text_line());

    let previous_text_line = args
        .try_get_object(1)
        .and_then(|o| o.as_display_object())
        .and_then(|o| o.as_text_line());

    let width = args.get_f64(2);
    let _line_offset = args.get_f64(3);
    let fit_something = args.get_bool(4);

    if width.is_nan() || width > MAX_LINE_WIDTH || (width < 0.0 && !fit_something) {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }
    let width = width.max(0.0);
    let width_twips = Twips::from_pixels(width);

    let content = block.content().expect("Guaranteed by AS checks");

    let mut text = WString::new();
    let mut specs = Vec::new();
    if let Err(HandleContentError::NullElementFormat) =
        collect_spans(content, &mut text, &mut specs)
    {
        // For some reason, FP handles this error as it handles an uncaught
        // exception, and returns `null` from this method.
        let error = make_error_2175(activation);
        Avm2::uncaught_error(activation, None, error, "Error creating TextLine");
        return Ok(Value::Null);
    }

    let start = if let Some(previous_text_line) = previous_text_line {
        previous_text_line.end_index() as usize
    } else {
        0
    };

    if start >= text.len() {
        // Covers end-of-block and content shrinking after lines were created.
        block.set_text_line_creation_result(Some(TextLineCreationResultValue::Complete));
        return Ok(Value::Null);
    }

    let hard_end = next_line_break(&text[start..], 0);
    let mut content_len = hard_end;
    while content_len > 0 && is_newline_char(text.at(start + content_len - 1)) {
        content_len -= 1;
    }
    let para_content = &text[start..start + content_len];

    let mut content_spans: Vec<TextSpan> = Vec::new();
    let mut is_device = true;
    {
        let mut pos = 0;
        for spec in &specs {
            let span_start = pos;
            let span_end = pos + spec.len;
            pos = span_end;
            if span_start <= start && start < span_end {
                is_device = spec.is_device;
            }
            if span_end <= start || span_start >= start + content_len {
                continue;
            }
            let overlap = span_end.min(start + content_len) - span_start.max(start);
            content_spans.push(TextSpan::with_length_and_format(overlap, &spec.format));
        }
    }

    let font_type = if is_device {
        FontType::Device
    } else {
        FontType::EmbeddedCFF
    };

    let movie = *activation.context.root_swf;

    let (consumed, display_len, is_last_line, is_emergency) = if content_len == 0 {
        (hard_end, 0, true, false)
    } else if width >= MAX_LINE_WIDTH {
        // Fast path: unwrapped line fits in one line without an extra wrap pass.
        (hard_end, content_len, true, false)
    } else {
        let format_spans = FormatSpans::from_str_and_spans(para_content, &content_spans);
        let params = LayoutParams {
            movie,
            is_input: false,
            is_word_wrap: true,
            font_type,
            justify_final_line: false,
        };
        let layout =
            lower_from_text_spans(&format_spans, activation.context, params, Some(width_twips));
        let lines = layout.lines();

        if let Some(first_line) = lines.first()
            && !fit_something
            && first_line.len() <= 1
            && first_line.bounds().width() > width_twips
        {
            block.set_text_line_creation_result(Some(
                TextLineCreationResultValue::InsufficientWidth,
            ));
            return Ok(Value::Null);
        }

        if lines.len() >= 2 {
            let c = lines[1].start().clamp(1, content_len);
            let emergency = c < content_len
                && !is_break_char(para_content.at(c - 1))
                && !is_break_char(para_content.at(c));
            (c, c, false, emergency)
        } else {
            (hard_end, content_len, true, false)
        }
    };

    let line_text = &text[start..start + display_len];

    let line_justification = block
        .text_justifier()
        .map(|j| j.get_slot(justifier_slots::_LINE_JUSTIFICATION))
        .map(|v| v.coerce_to_string(activation))
        .transpose()?;
    let should_justify = match line_justification {
        Some(ref s) => {
            let lj: &WStr = s;
            if lj == WStr::from_units(b"all") {
                true
            } else if lj == WStr::from_units(b"allButLast")
                || lj == WStr::from_units(b"allButMandatoryBreak")
            {
                !is_last_line
            } else {
                false
            }
        }
        None => false,
    };

    let text_line = if let Some(line) = line_to_use {
        line.reset_properties(activation.gc());
        line.fallback().set_width(activation.context, width);
        line
    } else {
        create_text_line(activation, width)
    };

    let text_line_instance = text_line.object2().expect("Already created the object2");
    let fallback = text_line.fallback();

    fallback.set_word_wrap(false, activation.context);
    fallback.set_is_device_font(activation.context, is_device);

    // Default format matches the starting run so terminator-only lines get real metrics.
    {
        let mut pos = 0;
        let line_format = specs.iter().find_map(|spec| {
            pos += spec.len;
            (start < pos).then_some(&spec.format)
        });
        if let Some(format) = line_format {
            fallback.set_new_text_format(format.clone());
        }
    }
    fallback.set_text(line_text, activation.context);

    {
        let mut pos = 0;
        for spec in &specs {
            let span_start = pos;
            let span_end = pos + spec.len;
            pos = span_end;
            let seg_start = span_start.max(start);
            let seg_end = span_end.min(start + display_len);
            if seg_start >= seg_end {
                continue;
            }
            fallback.set_text_format(
                seg_start - start,
                seg_end - start,
                spec.format.clone(),
                activation.context,
            );
        }
    }

    fallback.set_always_justify(should_justify, activation.context);
    if should_justify {
        fallback.set_text_format(
            0,
            display_len,
            TextFormat {
                align: Some(swf::TextAlign::Justify),
                ..Default::default()
            },
            activation.context,
        );
    }

    let gutter = EditText::GUTTER.to_pixels();
    let (measured_width, measured_height) = fallback.measure_text(activation.context);
    let field_width = if should_justify {
        width
    } else {
        measured_width.to_pixels()
    };
    fallback.set_width(activation.context, field_width + gutter * 2.0);
    fallback.set_height(
        activation.context,
        measured_height.to_pixels() + gutter * 2.0,
    );

    let line_index = if let Some(previous_text_line) = previous_text_line {
        previous_text_line.line_index() + 1
    } else {
        0
    };

    let raw_slice = &text[start..start + consumed];
    text_line.set_validity(TextLineValidity::Valid, activation.gc());
    text_line.set_text_block(Some(block), activation.gc());
    text_line.set_specified_width(width);
    text_line.set_baseline_zero(block.baseline_zero());
    text_line.set_raw_text_length(consumed as u32);
    text_line.set_display_len(display_len as u32);
    text_line.set_atom_spans(TextLine::build_atom_spans(raw_slice, display_len));
    text_line.set_begin_index(start as u32);
    text_line.set_end_index((start + consumed) as u32);
    text_line.set_line_index(line_index);

    if let Some(previous_line) = previous_text_line {
        text_line.set_previous_line(Some(previous_line), activation.gc());
        text_line.set_next_line(None, activation.gc());
        previous_line.set_next_line(Some(text_line), activation.gc());
    } else {
        text_line.set_previous_line(None, activation.gc());
        text_line.set_next_line(None, activation.gc());
        block.set_first_line(Some(text_line), activation.gc());
    }

    let result = if is_emergency {
        TextLineCreationResultValue::Emergency
    } else {
        TextLineCreationResultValue::Success
    };
    block.set_text_line_creation_result(Some(result));

    Ok(text_line_instance.into())
}

fn create_text_line<'gc>(activation: &mut Activation<'_, 'gc>, width: f64) -> TextLine<'gc> {
    let class = activation.avm2().classes().textline;
    let movie = *activation.context.root_swf;

    let fallback = EditText::new_fte(activation.context, movie, 0.0, 0.0, width, 15.0);
    let text_line = TextLine::new(activation.context, movie, fallback);
    initialize_for_allocator(activation.context, text_line.into(), class);

    text_line
}

enum HandleContentError {
    NullElementFormat,
}

struct SpanSpec {
    len: usize,
    format: TextFormat,
    is_device: bool,
}

fn collect_spans(
    content: ContentElementObject,
    text: &mut WString,
    specs: &mut Vec<SpanSpec>,
) -> Result<(), HandleContentError> {
    let data = content.element_data();

    match &*data {
        ElementData::Text {
            text: element_text, ..
        } => {
            // If `text` is `None`, FP ignores the element without checking `elementFormat`.
            if let Some(element_text) = element_text {
                let (format, is_device) = text_format_for(content)?;
                text.push_str(element_text);
                specs.push(SpanSpec {
                    len: element_text.len(),
                    format,
                    is_device,
                });
            }
        }
        ElementData::Group { elements } => {
            for element in elements {
                collect_spans(*element, text, specs)?;
            }
        }
        ElementData::Graphic => {
            // FP represents a graphic element as U+FDEF in the raw text.
            let (format, is_device) = text_format_for(content)?;
            text.push(0xFDEF);
            specs.push(SpanSpec {
                len: 1,
                format,
                is_device,
            });
        }
        ElementData::Invalid => {
            unreachable!(
                "TextBlock and GroupElement prevent holding user subclasses of ContentElement"
            )
        }
    }

    Ok(())
}

fn text_format_for(
    content: ContentElementObject,
) -> Result<(TextFormat, bool), HandleContentError> {
    let ef = content
        .element_format()
        .ok_or(HandleContentError::NullElementFormat)?;
    let fd = ef.font_description();
    let is_device = fd.font_lookup() == FontLookupValue::Device;
    Ok((ef.as_text_format(), is_device))
}

fn is_break_char(c: u16) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0A | 0x0D | 0x2028 | 0x2029)
}

fn is_newline_char(c: u16) -> bool {
    matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029)
}

fn next_line_break(text: &WStr, start: usize) -> usize {
    let remaining_text = &text[start..];
    let len = remaining_text.iter().position(is_newline_char).map(|pos| {
        if remaining_text.get(pos) == Some(0x0D) && remaining_text.get(pos + 1) == Some(0x0A) {
            pos + 2
        } else {
            pos + 1
        }
    });

    if let Some(len) = len {
        start + len
    } else {
        text.len()
    }
}
