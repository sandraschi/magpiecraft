(function () {
  const params = new URLSearchParams(location.search);
  const startSec = Math.max(0, parseFloat(params.get("t") || "0") || 0);
  const desktop = params.get("desktop") === "1";
  let sceneId = params.get("scene") || window.VIZ_DEFAULT || "prism-waves";
  const canvas = document.getElementById("c");
  const hint = document.getElementById("hint");
  const badge = document.getElementById("badge");
  const picker = document.getElementById("picker");

  const vertSrc = `#version 300 es
    in vec2 a_pos;
    out vec2 v_uv;
    void main() {
      v_uv = a_pos * 0.5 + 0.5;
      gl_Position = vec4(a_pos, 0.0, 1.0);
    }`;

  const scenes = window.VIZ_SCENES || [];
  const sceneById = Object.fromEntries(scenes.map((s) => [s.id, s]));

  function compile(gl, type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      console.error(gl.getShaderInfoLog(s), src.slice(0, 200));
      return null;
    }
    return s;
  }

  const gl = canvas.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "high-performance" });
  if (!gl) {
    hint.textContent = "WebGL2 is not available in this browser.";
    hint.style.display = "block";
    return;
  }

  let prog = null;
  let uRes, uTime, uBass, uMid, uHigh, uBpm, uBeat;
  const levels = { bass: 0, mid: 0, high: 0, beat: 0, bpm: 128 };
  let prevBass = 0;
  let ctx = null;
  let analyser = null;
  let freq = null;
  const t0 = performance.now();

  function buildProgram(fragSrc) {
    if (prog) gl.deleteProgram(prog);
    const vs = compile(gl, gl.VERTEX_SHADER, vertSrc);
    const fs = compile(gl, gl.FRAGMENT_SHADER, fragSrc);
    if (!vs || !fs) return false;
    prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error(gl.getProgramInfoLog(prog));
      return false;
    }
    gl.useProgram(prog);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
      -1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1,
    ]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, "a_pos");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    uRes = gl.getUniformLocation(prog, "u_resolution");
    uTime = gl.getUniformLocation(prog, "u_time");
    uBass = gl.getUniformLocation(prog, "u_bass");
    uMid = gl.getUniformLocation(prog, "u_mid");
    uHigh = gl.getUniformLocation(prog, "u_high");
    uBpm = gl.getUniformLocation(prog, "u_bpm");
    uBeat = gl.getUniformLocation(prog, "u_beat");
    return true;
  }

  function setScene(id) {
    const s = sceneById[id] || scenes[0];
    if (!s) return;
    sceneId = s.id;
    if (!buildProgram(s.frag)) {
      hint.textContent = "Shader compile failed for " + s.name;
      hint.style.display = "block";
      return;
    }
    badge.textContent = "MagpieCraft · " + s.name;
    const url = new URL(location.href);
    url.searchParams.set("scene", sceneId);
    history.replaceState(null, "", url);
    picker.querySelectorAll("button").forEach((btn) => {
      btn.classList.toggle("on", btn.dataset.scene === sceneId);
    });
  }

  scenes.forEach((s) => {
    const b = document.createElement("button");
    b.type = "button";
    b.dataset.scene = s.id;
    b.textContent = s.name;
    b.addEventListener("click", () => setScene(s.id));
    picker.appendChild(b);
  });

  async function wireTrack() {
    ctx = new AudioContext({ latencyHint: "playback" });
    analyser = ctx.createAnalyser();
    analyser.fftSize = 4096;
    analyser.smoothingTimeConstant = 0.68;
    freq = new Uint8Array(analyser.frequencyBinCount);

    if (desktop) {
      hint.innerHTML = "Share <strong>desktop audio</strong> in the browser prompt.";
      hint.style.display = "block";
      try {
        const stream = await navigator.mediaDevices.getDisplayMedia({ audio: true, video: false });
        hint.style.display = "none";
        ctx.createMediaStreamSource(stream).connect(analyser);
        analyser.connect(ctx.destination);
        return;
      } catch {
        hint.textContent = "Desktop audio not shared.";
      }
    }

    const audio = new Audio("/now-playing");
    audio.crossOrigin = "anonymous";
    audio.addEventListener("loadedmetadata", () => {
      if (startSec > 0) audio.currentTime = startSec;
    }, { once: true });
    const src = ctx.createMediaElementSource(audio);
    src.connect(analyser);
    analyser.connect(ctx.destination);
    try {
      await audio.play();
      hint.style.display = "none";
    } catch {
      hint.textContent = "Click to start audio.";
      hint.style.display = "block";
      document.addEventListener("click", async () => {
        hint.style.display = "none";
        await ctx.resume();
        await audio.play();
      }, { once: true });
    }
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2.0);
    canvas.width = Math.max(16, Math.floor(canvas.clientWidth * dpr));
    canvas.height = Math.max(16, Math.floor(canvas.clientHeight * dpr));
    gl.viewport(0, 0, canvas.width, canvas.height);
  }
  window.addEventListener("resize", resize);
  resize();

  function tickLevels() {
    if (!analyser || !freq) return;
    analyser.getByteFrequencyData(freq);
    const n = freq.length;
    let bass = 0, mid = 0, high = 0;
    const bEnd = Math.floor(n * 0.06);
    const mEnd = Math.floor(n * 0.32);
    for (let i = 0; i < bEnd; i++) bass += freq[i];
    for (let i = bEnd; i < mEnd; i++) mid += freq[i];
    for (let i = mEnd; i < n; i++) high += freq[i];
    levels.bass = bass / bEnd / 255;
    levels.mid = mid / (mEnd - bEnd) / 255;
    levels.high = high / (n - mEnd) / 255;
    const kick = Math.max(0, levels.bass - prevBass - 0.02);
    prevBass = levels.bass * 0.85 + prevBass * 0.15;
    levels.beat = Math.min(1, kick * 4.5 + levels.bass * 0.35);
  }

  function frame() {
    if (!prog) {
      requestAnimationFrame(frame);
      return;
    }
    tickLevels();
    const t = (performance.now() - t0) / 1000;
    gl.uniform2f(uRes, canvas.width, canvas.height);
    gl.uniform1f(uTime, t);
    gl.uniform1f(uBass, levels.bass);
    gl.uniform1f(uMid, levels.mid);
    gl.uniform1f(uHigh, levels.high);
    gl.uniform1f(uBpm, levels.bpm);
    gl.uniform1f(uBeat, levels.beat);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
    requestAnimationFrame(frame);
  }

  window.addEventListener("keydown", (e) => {
    const idx = parseInt(e.key, 10);
    if (idx >= 1 && idx <= 9 && scenes[idx - 1]) setScene(scenes[idx - 1].id);
  });

  setScene(sceneId);
  wireTrack().then(() => {
    if (ctx && ctx.state === "suspended") {
      document.addEventListener("click", () => ctx.resume(), { once: true });
    }
    requestAnimationFrame(frame);
  });
})();