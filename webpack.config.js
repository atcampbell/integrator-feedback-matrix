const path = require("path");
const CopyPlugin = require("copy-webpack-plugin");
const WasmPackPlugin = require("@wasm-tool/wasm-pack-plugin");
const HtmlWebpackPlugin = require("html-webpack-plugin");

const dist = path.resolve(__dirname, "dist");

// The stock plugin starts a new wasm-pack build on every file change, even if
// one is already running. Two builds writing to `pkg/` at once corrupt each
// other's output and fail with "ERROR in Rust compilation". This queues each
// build behind the previous one so only one runs at a time.
//
// `_compile` is internal to the plugin, so check this still works after
// upgrading @wasm-tool/wasm-pack-plugin.
class SerialWasmPackPlugin extends WasmPackPlugin {
    _compile(watching) {
        this._queue = (this._queue || Promise.resolve()).then(() => super._compile(watching));
        return this._queue;
    }
}

// `npm start` passes `--mode development`: Rust is built with `wasm-pack --dev`
// (no LTO, much faster rebuilds). `npm run build` uses production: an
// optimised release build.
module.exports = (env, argv) => {
    const mode = argv.mode || "production";

    return {
        mode,
        entry: {
            index: "./index.js"
        },
        output: {
            path: dist,
            filename: "[name].js"
        },
        experiments: {
            syncWebAssembly: true
        },
        devServer: {
            static: {
                directory: dist
            },
        },
        plugins: [
            new HtmlWebpackPlugin({
                template: 'index.html'
            }),
            new SerialWasmPackPlugin({
                crateDirectory: __dirname,
                outName: "index",
                forceMode: mode,
            }),
        ]
    };
};
