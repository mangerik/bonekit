// Added by tests/measure-web.sh to the exported page. Says which GPU draws, and times the game's own work in each frame,
// because the time between frames never drops below the refresh interval of the screen.
(() => {
	const work = [];
	const raf = window.requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (step) => raf((now) => {
		const start = performance.now();
		step(now);
		work.push(performance.now() - start);
	});
	const log = console.log.bind(console);
	console.log = (...all) => {
		log(...all);
		const frames = /(\d+) frames: average/.exec(all.join(' '));
		if (!frames) return;
		const last = work.slice(-Number(frames[1])).sort((a, b) => a - b);
		const at = (part) => last[Math.min(last.length - 1, Math.floor(last.length * part))].toFixed(2);
		const average = (last.reduce((a, b) => a + b, 0) / last.length).toFixed(2);
		const gl = document.createElement('canvas').getContext('webgl2');
		const info = gl.getExtension('WEBGL_debug_renderer_info');
		log(`  main thread per frame: average ${average} ms, median ${at(0.5)} ms, 99% under ${at(0.99)} ms, longest ${at(1)} ms`);
		log(`  ${navigator.userAgent.match(/Chrome\/[\d.]+/)}, page ${innerWidth}x${innerHeight} at ${devicePixelRatio}x, screen ${screen.width}x${screen.height}, GPU ${gl.getParameter(info.UNMASKED_RENDERER_WEBGL)}`);
		log('MEASURED');
	};
})();
