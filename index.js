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
                // Changing the channel count resets the network.
                {
                    name: 'num_channels',
                    label: 'channels',
                    options: [2, 3, 4, 6, 8, 16, 32, 64],
                    value: 16,
                    tooltip: 'Number of channels in the network. Changing it resets the network.',
                },
                { name: 'cross_feedback', label: 'cross-channel feedback', value: 0.75 },
                { name: 'integrator_coefficients', label: 'integrator coefficients', value: 0, random: true },
            ],
        },
        // Each channel's output stage, after its phaser loop.
        {
            title: 'Output',
            group: 'main',
            params: [
                { name: 'drive', label: 'drive', value: 0.5, random: true },
                { name: 'channel_level_offset', label: 'level offset', value: 0 },
            ],
        },
        // Each channel's phaser loop. The widest section, in its own group so
        // it wraps onto its own row on smaller screens.
        {
            title: 'Phaser',
            group: 'channel',
            // Defaults chosen so every part of the loop is audible from the
            // first start, without ringing indefinitely. Random amounts give
            // each channel its own notches, pitch and brightness.
            params: [
                // 0.7 = allpass coefficient about 0.4: real phase notches (at
                // 0.5, coefficient 0, the allpasses are just a short delay).
                {
                    name: 'phaser_coefficients',
                    label: 'coefficients',
                    value: 0.7,
                    bipolar: true,
                    random: true,
                    random_value: 0.2,
                },
                // How much goes round the whole loop: resonance. 0.75 =
                // feedback 0.5, clearly resonant but far from runaway.
                { name: 'phaser_feedback', label: 'feedback', value: 0.75, bipolar: true, random: true, random_value: 0.1 },
                // The allpass delay inside the loop. 0.05 = about 1.5 samples,
                // almost no delay. Random 0.1 keeps channels within 1–2
                // samples; a larger random would wrap some channels round to
                // the longest delays.
                { name: 'delay_samples', label: 'delay', value: 0.05, random: true, random_value: 0.1 },
                // The allpass delay's own feedback: smears repeats into a wash.
                // 0.65 = 0.3, a light smear.
                { name: 'delay_feedback', label: 'diffusion', value: 0.65, bipolar: true, random: true, random_value: 0.1 },
                // 0 = no damping (20kHz cutoff), 1 = heavy damping (200Hz).
                // 0.3 = about 5kHz: takes the harsh top off the resonances.
                { name: 'phaser_damping', label: 'damping', value: 0.3, random: true, random_value: 0.2 },
                // How much of the phaser is heard. Bipolar: centre = dry only,
                // right = full phaser, left = inverted wet ("negative"
                // phaser). 0.85 = depth 0.7, mostly phased.
                { name: 'phaser_depth', label: 'depth', value: 0.85, bipolar: true, random: true, random_value: 0.1 },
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

    // Knob sizes in pixels: the main knob for each parameter, and the small
    // random knob attached to it.
    const KNOB_SIZE = 40;
    const RANDOM_KNOB_SIZE = 26;

    // A hidden 0–1 range input carrying a `data-param` name; knobs control it.
    const param_input = (name, value) => {
        const input = document.createElement('input');
        Object.assign(input, { id: name, type: 'range', min: 0, max: 1, step: 0.001, value });
        input.dataset.param = name;
        return input;
    };

    // Add a knob to `container`. `tooltip`, if given, appears when hovering.
    const add_knob = (container, name, value, { bipolar = false, label, tooltip } = {}) => {
        const cell = element('div', 'knob-cell');
        if (tooltip != null) {
            cell.title = tooltip;
        }
        const input = param_input(name, value);
        cell.append(input);
        createKnob(input, { bipolar, label, size: KNOB_SIZE });
        container.append(cell);
    };

    // Add a value knob with its random knob attached at the bottom right, as
    // one control. The value knob shows the random spread as a light band
    // around its value: the range each channel can land in.
    const add_random_pair = (container, param, label) => {
        const cell = element('div', 'knob-cell knob-pair');
        const value_input = param_input(param.name, param.value);
        const random_input = param_input(`${param.name}_random`, param.random_value ?? 0);
        const random_cell = element('div', 'knob-random');
        random_cell.title = 'Random offset per channel';
        cell.append(value_input, random_cell);
        random_cell.append(random_input);
        createKnob(value_input, {
            bipolar: param.bipolar,
            label,
            size: KNOB_SIZE,
            spread_input: random_input,
        });
        createKnob(random_input, { label: `${label} random offset per channel`, size: RANDOM_KNOB_SIZE });
        // A small caption under the random knob says what it does.
        random_cell.append(element('div', 'knob-random-caption', 'random'));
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

        if (param.options) {
            // A dropdown instead of a knob. It carries a data-param name, so
            // its value reaches Rust like a knob's.
            const cell = element('div', 'select-cell');
            if (param.tooltip != null) {
                cell.title = param.tooltip;
            }
            const select = document.createElement('select');
            select.id = param.name;
            select.dataset.param = param.name;
            select.setAttribute('aria-label', full_label);
            for (const option of param.options) {
                select.append(new Option(String(option), option));
            }
            select.value = String(param.value);
            cell.append(select);
            knobs.append(cell);
        } else if (param.random) {
            add_random_pair(knobs, param, full_label);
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
    // 'channel', which sets the order. `data-columns` is how many grid
    // columns the panel spans: one per parameter.
    for (const section of SECTIONS) {
        const section_el = element('section', 'section');
        section_el.dataset.columns = section.params.length;
        const params_el = element('div', 'section-params');
        section_el.append(element('h2', 'section-title', section.title), params_el);
        for (const param of section.params) {
            add_param(params_el, section.title, param);
        }
        document.getElementById(`group-${section.group}`).append(section_el);
    }

    // Keep the knobs in each row of panels level, without reserving room for
    // three-line labels everywhere: every label in a row gets the height of
    // that row's tallest label. Labels sit at the bottom of that space, so
    // the knobs below them line up. Re-run when wrapping can change.
    const control_sections = [...document.querySelectorAll('#controls .section')];
    const align_label_rows = () => {
        const rows = new Map();
        for (const section of control_sections) {
            const labels = [...section.querySelectorAll('.param-label')];
            for (const label of labels) {
                label.style.minHeight = '';
            }
            const top = Math.round(section.getBoundingClientRect().top);
            rows.set(top, [...(rows.get(top) ?? []), ...labels]);
        }
        for (const labels of rows.values()) {
            const tallest = Math.max(0, ...labels.map((label) => label.getBoundingClientRect().height));
            for (const label of labels) {
                label.style.minHeight = `${tallest}px`;
            }
        }
    };

    // The controls sit on one column grid (see .sections in index.html).
    // Choose how many columns fit the window, then trim to the widest row so
    // the app is exactly as wide as its widest row and stays centred. Panels
    // are placed in order and move whole to the next row when they don't
    // fit, the same rule the grid itself follows. On small screens, a panel
    // wider than the whole screen folds its knobs onto extra rows.
    const COLUMN = 88; // must match --column in index.html
    const PANEL_GAP = 8; // must match --panel-gap in index.html
    const controls_grid = document.getElementById('controls');
    const visualisations = document.querySelector('.output');
    const layout_grid = () => {
        const style = getComputedStyle(controls_grid);
        const padding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
        const available = document.documentElement.clientWidth - padding;
        const spans = control_sections.map((panel) => Number(panel.dataset.columns));
        // At least two columns, for the buttons, even on the smallest screens.
        const columns = Math.max(2, Math.floor((available + PANEL_GAP) / (COLUMN + PANEL_GAP)));
        const rows = [];
        control_sections.forEach((panel, index) => {
            // A panel wider than the screen folds: it takes every column
            // available, and its knobs continue on extra rows inside it.
            const span = Math.min(spans[index], columns);
            let row = rows.at(-1);
            if (row == null || row.used + span > columns) {
                row = { panels: [], used: 0 };
                rows.push(row);
            }
            row.panels.push({ panel, span });
            row.used += span;
        });
        const widest_row = Math.max(...rows.map((row) => row.used));
        // The last panel in each row stretches to the end of the widest row,
        // so every row ends level and there are no gaps.
        for (const { panels, used } of rows) {
            panels.forEach(({ panel, span }, index) => {
                const stretch = index === panels.length - 1 ? widest_row - used : 0;
                panel.style.gridColumn = `span ${span + stretch}`;
            });
        }
        controls_grid.style.gridTemplateColumns = `repeat(${widest_row}, ${COLUMN}px)`;

        // The visualisations use the full window width, up to the width the
        // controls have when they all fit on one row.
        const all_columns = spans.reduce((sum, span) => sum + span, 0);
        const one_row_width = all_columns * (COLUMN + PANEL_GAP) - PANEL_GAP + padding;
        visualisations.style.width = `${Math.min(document.documentElement.clientWidth, one_row_width)}px`;

        align_label_rows();
    };
    window.addEventListener('resize', layout_grid);
    // Label heights can change once fonts finish loading.
    document.fonts.ready.then(layout_grid);
    layout_grid();

    // The synth is created on the first start and then kept: stop pauses the
    // audio rather than destroying it, so the matrix weights survive.
    let handle = null;
    let playing = false;

    const play_button = document.getElementById('play');
    play_button.addEventListener('click', () => {
        if (handle == null) {
            // On iPhone and iPad, Web Audio is muted while the ringer switch
            // is on silent. Declaring the page as media playback makes it play
            // regardless, like a music app. Safari 16.4+ supports this; other
            // browsers don't have `navigator.audioSession` and skip it.
            if (navigator.audioSession) {
                navigator.audioSession.type = 'playback';
            }
            // Created inside a click because browsers only allow audio to
            // start from a user gesture.
            handle = rust_module.start(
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
            // Only the knobs: dropdowns such as the channel count are left
            // alone (changing it would reset the network).
            if (input.type === 'range') {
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
