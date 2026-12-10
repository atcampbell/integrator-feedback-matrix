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
        intensity: 12,
        // Standard audio vectorscope layout: mono vertical, left up-left,
        // right up-right, out of phase horizontal.
        mid_side: true,
    });

    // Matrix weights and per-channel meters, redrawn every animation frame.
    const network_view = createNetworkView(document.getElementById('network'));

    // Every parameter knob is generated from this list, one section per entry,
    // added to the group in index.html named by `group`. Labels are short
    // because the section title gives the context; screen readers get the
    // section title plus the label.
    //
    // Each value is 0–1 and is mapped to the real range in Rust.
    // `bipolar: true` marks parameters that Rust maps to -1 → 1 (0.5 is zero):
    // their knob has a centre marker and fills from the centre. `random: true`
    // adds a random knob, sent to Rust as `<name>_random`, which gives each
    // channel its own random offset; it starts at `random_value` (default 0).
    const SECTIONS = [
        // How the network behaves as a whole: coupling between channels, and
        // how fast each channel's state moves.
        {
            title: 'Network',
            group: 'main',
            params: [
                { name: 'cross_feedback', label: 'cross-channel feedback', value: 0.75 },
                { name: 'integrator', label: 'integrator coefficients', value: 0, random: true },
            ],
        },
        // Each channel's output stage, after its phaser loop.
        {
            title: 'Output',
            group: 'main',
            params: [
                // Bipolar: centre = dry only, right = full phaser (the
                // default), left = inverted wet ("negative" phaser).
                { name: 'phaser_depth', label: 'depth', value: 1, bipolar: true },
                { name: 'drive', label: 'drive', value: 0.5 },
                { name: 'channel_level_offset', label: 'level offset', value: 0 },
            ],
        },
        // Each channel's phaser loop. The widest section, in its own group so
        // it wraps onto its own row on smaller screens.
        {
            title: 'Phaser',
            group: 'channel',
            params: [
                {
                    name: 'phaser_coefficients',
                    label: 'coefficients',
                    value: 0.5,
                    bipolar: true,
                    random: true,
                    random_value: 0.5,
                },
                // The allpass delay inside the loop.
                { name: 'delay_samps', label: 'delay', value: 0, random: true, random_value: 0.5 },
                // The allpass delay's own feedback: smears repeats into a wash.
                { name: 'delay_feedback', label: 'diffusion', value: 0.5, bipolar: true },
                // How much goes round the whole loop: resonance.
                { name: 'phaser_feedback', label: 'feedback', value: 0.75, bipolar: true },
                // 0 = no damping (20kHz cutoff), 1 = heavy damping (200Hz).
                { name: 'phaser_damping', label: 'damping', value: 0 },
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
    // `tooltip`, if given, is shown when hovering over its knob.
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
        container.append(group);
    };

    // Each section goes into its group: 'main' (with the buttons) or
    // 'channel'. The groups wrap as units; see .section-group in index.html.
    for (const section of SECTIONS) {
        const section_el = element('section', 'section');
        const params_el = element('div', 'section-params');
        section_el.append(element('h2', 'section-title', section.title), params_el);
        for (const param of section.params) {
            add_param(params_el, section.title, param);
        }
        document.getElementById(`group-${section.group}`).append(section_el);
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

    // Move every knob to a random point in its range.
    const randomise_button = document.getElementById('randomise');
    randomise_button.addEventListener('click', () => {
        for (const input of param_inputs) {
            randomise_param(input);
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
