import { createScope } from './js/scope.js';
import { createKnob } from './js/knob.js';
import { createNetworkView } from './js/network_view.js';

import('./pkg').catch(console.error).then((rust_module) => {
    const SCOPE_ZOOM = 1;
    const AXIS_RANGE = {
        x: [-SCOPE_ZOOM, SCOPE_ZOOM],
        y: [-SCOPE_ZOOM, SCOPE_ZOOM],
        z: [-SCOPE_ZOOM, SCOPE_ZOOM],
    };
    // Which axes to plot horizontally and vertically: any of 'x', 'y', 'z'.
    const SCOPE_H = 'x';
    const SCOPE_V = 'y';

    // `history`: how many recent points are drawn (more = steadier, slower to
    // change). `refresh_hz`: maximum redraws per second (lower = calmer).
    // `intensity`: beam brightness; segments up to this many canvas pixels
    // long are drawn darkest, longer (faster) ones fainter. Higher = darker.
    const scope = createScope(document.getElementById('scope'), AXIS_RANGE[SCOPE_H], AXIS_RANGE[SCOPE_V], {
        history: 2048,
        refresh_hz: 30,
        intensity: 14,
        // Standard audio vectorscope layout: mono vertical, left up-left,
        // right up-right, out of phase horizontal.
        mid_side: true,
    });

    // Matrix weights and per-channel meters, redrawn every animation frame.
    const network_view = createNetworkView(document.getElementById('network'));

    // Every parameter knob is generated from this list, one section per entry,
    // placed after the Transport section in index.html. Labels are short
    // because the section title gives the context; screen readers get the
    // section title plus the label.
    //
    // Each value is 0–1 and is mapped to the real range in Rust.
    // `bipolar: true` marks parameters that Rust maps to -1 → 1 (0.5 is zero):
    // their knob has a centre marker and fills from the centre. `random: true`
    // adds a random knob, sent to Rust as `<name>_random`, which gives each
    // channel its own random offset; it starts at `random_value` (default 0).
    const SECTIONS = [
        {
            title: 'Network',
            params: [
                { name: 'integrator', label: 'integrator level coefficients', value: 0, random: true },
                { name: 'cross_feedback', label: 'cross-channel feedback', value: 0.75 },
                { name: 'channel_level_offset', label: 'channel level offset', value: 0 },
                { name: 'drive', label: 'drive', value: 0.5 },
            ],
        },
        {
            title: 'Phaser',
            params: [
                // random 1 gives every channel its own random coefficient
                // across the whole -1 → 1 range.
                {
                    name: 'phaser_coefficients',
                    label: 'coefficients',
                    value: 0.5,
                    bipolar: true,
                    random: true,
                    random_value: 1,
                },
                { name: 'phaser_feedback', label: 'feedback', value: 0.75, bipolar: true },
            ],
        },
        {
            title: 'Phaser delay',
            params: [
                { name: 'delay_samps', label: 'time', value: 0, random: true },
                { name: 'delay_feedback', label: 'feedback', value: 0.5, bipolar: true },
            ],
        },
    ];

    const element = (tag, class_name, text) => {
        const el = document.createElement(tag);
        el.className = class_name;
        if (text != null) {
            el.textContent = text;
        }
        return el;
    };

    // Add a knob to `container`, backed by a hidden 0–1 range input that
    // carries the `data-param` name. `caption` (e.g. "value") is shown under
    // the knob; a "\n" in it starts a new line. `tooltip`, if given, appears
    // when hovering over the knob and its caption.
    const add_knob = (container, name, value, { bipolar = false, label, caption, tooltip } = {}) => {
        const cell = element('div', 'knob-cell');
        if (tooltip != null) {
            cell.title = tooltip;
        }
        const input = document.createElement('input');
        Object.assign(input, { id: name, type: 'range', min: 0, max: 1, step: 0.001, value });
        input.dataset.param = name;
        cell.append(input);
        createKnob(input, { bipolar, label });
        if (caption != null) {
            cell.append(element('div', 'knob-caption', caption));
        }
        container.append(cell);
    };

    // Add one parameter (its name and knob, or value and random knobs) to
    // `container`. `section_title` is added to the name for screen readers.
    // A param with `randomise: false` is left alone by "randomise controls",
    // and `tooltip` is shown when hovering over its knob.
    const add_param = (container, section_title, param) => {
        const full_label = `${section_title} ${param.label}`;
        const group = element('div', 'param');
        const knobs = element('div', 'param-knobs');
        group.append(element('div', 'param-label', param.label), knobs);

        if (param.random) {
            add_knob(knobs, param.name, param.value, {
                bipolar: param.bipolar,
                label: full_label,
                caption: 'value',
            });
            // The random amount is always 0–1: how far each channel can move.
            add_knob(knobs, `${param.name}_random`, param.random_value ?? 0, {
                label: `${full_label} random offset per channel`,
                caption: 'random\nper channel',
                tooltip: 'Random offset per channel',
            });
        } else {
            add_knob(knobs, param.name, param.value, {
                bipolar: param.bipolar,
                label: full_label,
                tooltip: param.tooltip,
            });
        }
        if (param.randomise === false) {
            for (const input of knobs.querySelectorAll('[data-param]')) {
                input.dataset.noRandomise = '';
            }
        }
        container.append(group);
    };

    // Glide: how long "randomise network" takes to reach the new network. A
    // small knob under that button, with the time written next to it. Rust
    // maps the 0–1 value to 10ms → 10s on a log scale (glide_samples_from_amount
    // in synth.rs); the display below uses the same mapping. "Randomise
    // controls" leaves it alone: it's a setting, not part of the sound.
    const GLIDE_MIN_MS = 10;
    const GLIDE_MAX_MS = 10000;
    const glide_ms = (amount) => GLIDE_MIN_MS * Math.pow(GLIDE_MAX_MS / GLIDE_MIN_MS, amount);
    const format_ms = (ms) => (ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);
    {
        const control = document.getElementById('glide-control');
        const input = document.createElement('input');
        Object.assign(input, { id: 'glide', type: 'range', min: 0, max: 1, step: 0.001, value: 0.4 });
        input.dataset.param = 'glide';
        input.dataset.noRandomise = '';
        const time = element('span', 'glide-value');
        const show_time = () => {
            time.textContent = format_ms(glide_ms(parseFloat(input.value)));
        };
        input.addEventListener('input', show_time);
        control.append(input);
        createKnob(input, { label: 'Randomise network glide time' });
        control.append(time);
        show_time();
    }

    const controls = document.getElementById('controls');
    for (const section of SECTIONS) {
        const section_el = element('section', 'section');
        const params_el = element('div', 'section-params');
        section_el.append(element('h2', 'section-title', section.title), params_el);
        for (const param of section.params) {
            add_param(params_el, section.title, param);
        }
        controls.append(section_el);
    }

    // The synth is created on the first start and then kept: stop pauses the
    // audio rather than destroying it, so the matrix weights survive.
    let handle = null;
    let playing = false;

    const play_button = document.getElementById('play');
    play_button.addEventListener('click', () => {
        if (handle == null) {
            // Created inside a click because browsers only allow audio to
            // start from a user gesture.
            handle = rust_module.beep(
                param_inputs.map((input) => input.dataset.param),
                Float64Array.from(param_inputs, param_value),
            );
            playing = true;
        } else if (playing) {
            handle.pause();
            playing = false;
        } else {
            handle.play();
            playing = true;
        }
        play_button.value = playing ? 'stop' : 'start';
        play_button.classList.toggle('active', playing);
    });

    // Move every knob to a random point in its range, except glide: the glide
    // time is a setting, not part of the sound.
    const randomise_button = document.getElementById('randomise');
    randomise_button.addEventListener('click', () => {
        for (const input of param_inputs) {
            if (!('noRandomise' in input.dataset)) {
                randomise_param(input);
            }
        }
    });

    // New random matrix weights. Before the first start there's no synth yet;
    // it gets random weights when it's created.
    const randomise_matrix_button = document.getElementById('randomise-matrix');
    randomise_matrix_button.addEventListener('click', () => {
        if (handle != null) {
            handle.randomise_matrix();
        }
    });

    // Every element with a `data-param="name"` attribute is sent to Rust under
    // that name. An element with the id `<name>-value`, if there is one, shows
    // the current value (the knobs don't have one).
    const param_inputs = [...document.querySelectorAll('[data-param]')];
    const param_value = (input) => parseFloat(input.value);

    // Move one slider to a random point in its range.
    const randomise_param = (input) => {
        const min = parseFloat(input.min);
        const max = parseFloat(input.max);
        input.value = min + Math.random() * (max - min);
        // Run the slider's own listener, which updates its display and sends
        // the new value to Rust.
        input.dispatchEvent(new Event('input'));
    };

    for (const input of param_inputs) {
        const name = input.dataset.param;
        const display = document.getElementById(`${name}-value`);
        input.addEventListener('input', () => {
            if (display != null) {
                display.textContent = input.value;
            }
            if (handle != null) {
                handle.set_param(name, param_value(input));
            }
        });
    }

    const animate = () => {
        if (handle != null && playing) {
            const points = handle.take_points(); // has .x, .y, .z Float32Arrays
            scope.draw(points[SCOPE_H], points[SCOPE_V]);
            points.free(); // release the Rust-side memory

            const state = handle.network_state();
            network_view.draw({
                num_channels: state.num_channels,
                weights: state.weights,
                integrators: state.integrators,
                levels: state.levels,
            });
            state.free();
        }
        requestAnimationFrame(animate);
    };
    requestAnimationFrame(animate);
});
