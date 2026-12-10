import { createScope } from './js/scope.js';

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

    const scope = createScope(document.getElementById('scope'), AXIS_RANGE[SCOPE_H], AXIS_RANGE[SCOPE_V]);

    // Every parameter slider is generated from this list. Each value is 0–1
    // and is mapped to the real range in Rust. `random: true` adds a random
    // slider, sent to Rust as `<name>_random`, which gives each channel its own
    // random offset; it starts at `random_value` (default 0).
    const PARAMS = [
        { name: 'integrator', label: 'integrator level coefficients', value: 0, random: true },
        { name: 'phaser_feedback', label: 'phaser feedback', value: 0.75 },
        { name: 'cross_feedback', label: 'cross-channel feedback', value: 0.75 },
        // random 1 gives every channel its own random coefficient across the
        // whole -1 → 1 range.
        { name: 'phaser_coefficients', label: 'phaser coefficients', value: 0.5, random: true, random_value: 1 },
        { name: 'drive', label: 'drive', value: 0.5 },
        { name: 'channel_level_offset', label: 'channel level offset', value: 0 },
        { name: 'delay_samps', label: 'phaser delay time', value: 0.8, random: true },
        { name: 'delay_feedback', label: 'phaser delay feedback', value: 0.5 },
    ];

    // Add a 0–1 slider and its value display to `row`, optionally preceded by
    // a small label such as "random".
    const add_slider = (row, name, value, sublabel) => {
        if (sublabel != null) {
            row.append(` ${sublabel} `);
        }
        const input = document.createElement('input');
        Object.assign(input, { id: name, type: 'range', min: 0, max: 1, step: 0.001, value });
        input.dataset.param = name;
        const display = document.createElement('span');
        display.id = `${name}-value`;
        display.textContent = value;
        row.append(input, display);
    };

    const params_container = document.getElementById('params');
    for (const param of PARAMS) {
        const row = document.createElement('div');
        const label = document.createElement('label');
        label.htmlFor = param.name;
        label.textContent = param.label;
        row.append(label, ' ');
        if (param.random) {
            add_slider(row, param.name, param.value, 'value');
            add_slider(row, `${param.name}_random`, param.random_value ?? 0, 'random');
        } else {
            add_slider(row, param.name, param.value);
        }
        params_container.append(row);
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
    });

    // Move every parameter slider to a random point in its range.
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
    // the current value.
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
        // scope.fade();
        if (handle != null && playing) {
            const points = handle.take_points(); // has .x, .y, .z Float32Arrays
            scope.draw(points[SCOPE_H], points[SCOPE_V]);
            points.free(); // release the Rust-side memory
        }
        requestAnimationFrame(animate);
    };
    requestAnimationFrame(animate);
});
