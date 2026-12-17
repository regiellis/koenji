// Three.js r187, bundled locally so this scene also works on file://.
(() => {
  const canvas = document.getElementById('railway');
  const button = document.getElementById('motion');
  if (!window.THREE) return;
  const context = canvas.getContext('webgl2', { alpha: true, antialias: true });
  if (!context) return;

  const renderer = new THREE.WebGLRenderer({ canvas, context, alpha: true, antialias: true });
  const scene = new THREE.Scene();
  const camera = new THREE.OrthographicCamera(-500, 500, 320, 0, 1, 600);
  camera.position.z = 300;

  // Each layer shares one draw call, including the lit windows and roof details.
  const geometry = new THREE.BoxGeometry();
  const material = new THREE.MeshBasicMaterial();
  const box = new THREE.Object3D();
  let parts = [];
  function block(x, y, z, w, h, color, angle = 0, depth = .5) {
    box.position.set(x, y, z);
    box.scale.set(w, h, depth);
    box.rotation.z = angle;
    box.updateMatrix();
    parts.push([box.matrix.clone(), color]);
  }
  function beam(x, y, endX, endY, z, thickness, color) {
    block((x + endX)/2, (y + endY)/2, z, Math.hypot(endX - x, endY - y),
      thickness, color, Math.atan2(endY - y, endX - x));
  }
  // block() reuses one Object3D as a scratch transform. Each clone records
  // the pose at that moment. The layer can now move all its parts together.
  function layer(z) {
    const group = new THREE.InstancedMesh(geometry, material, parts.length);
    parts.forEach(([matrix, color], i) => {
      group.setMatrixAt(i, matrix);
      group.setColorAt(i, new THREE.Color(color));
    });
    group.position.z = z;
    scene.add(group);
    parts = [];
    return group;
  }

  let seed = 101;
  function random() {
    seed = seed * 16807 % 2147483647;
    return seed / 2147483647;
  }
  // Distant skyline, rooftop water tanks, aerials and apartment balconies.
  const districts = [];
  for (const [i, color] of ['#ac6660', '#754b50', '#422f39', '#28252e'].entries()) {
    for (let x = -1250; x < 1300;) {
      const w = 16 + random() * (26 + i * 10);
      const h = 57 + (1 - i / 5) * (35 + random() * 63) + Math.sin(x / 78) * 18;
      const roof = x + w * .25;
      block(x, h/2, 0, w, h, color);
      block(roof, h, 1, w * .32, 6 + random() * 16, color);
      if (random() > .48) {
        block(roof, h + 12, 2, 1, 29, color);
        block(roof, h + 23, 2, 12, 1, color);
        block(roof, h + 20, 2, 9, 1, color);
      }
      if (i > 0) {
        for (let y = h - 6; y > 35; y -= 8) {
          for (let win = x - w/2 + 5; win < x + w/2 - 3; win += 7) {
            if (random() < .26) block(win, y, 2, 4, 2.5, random() < .2 ? '#ffa95c' : '#bc7454');
          }
        }
      }
      x += w + random() * 6;
    }
    districts.push(layer(-200 + i * 30));
  }

  const steel = '#14151e', ink = '#0e1118';
  // Railway viaduct and overhead contact lines.
  block(0, 25, 0, 2600, 19, steel);
  block(0, 39, 0, 2600, 4, ink);
  block(0, 35, 1, 2600, 1, '#b46446');
  for (let x = -1300; x < 1300; x += 240) {
    block(x, 0, 0, 34, 45, ink);
    block(x, 15, 1, 52, 9, steel);
    block(x, 103, 0, 4, 139, steel);
    block(x + 8, 150, 0, 44, 3, steel);
    beam(x, 169, x + 29, 150, 1, 1.6, steel);
    beam(x, 115, x + 29, 150, 1, 1.7, steel);
    block(x + 24, 139, 1, 2, 20, steel);
    block(x + 24, 134, 2, 6, 5, ink);
    for (let j = 0; j < 8; j++) {
      const sag = n => 146 - Math.sin(Math.PI * n/8) * 13;
      const at = x + 24 + j * 30;
      beam(at, sag(j), at + 30, sag(j + 1), 0, 1.3, steel);
      block(at, (sag(j) + 123)/2, 0, .8, sag(j) - 123, steel);
    }
  }
  block(0, 123, 1, 2600, 1.6, steel);
  layer(-60);

  // Orange-striped commuter cars with paired doors, suspension and pantographs.
  const length = 250;
  for (let car = 0; car < 9; car++) {
    const x = car * length;
    block(x, 67, 0, 249, 34, steel, 0, 10);
    block(x, 69, 6, 244, 38, '#61555a');
    block(x, 69, 7, 244, 33, '#403c46');
    block(x, 88, 7, 240, 4, '#312c37');
    block(x, 90, 8, 238, 1.3, '#e98d54');
    block(x, 61, 8, 244, 5, '#ed732e');
    block(x, 50, 8, 242, 4, steel);
    block(x, 45, 8, 102, 8, '#22212b');
    for (const side of [-1, 1]) {
      block(x + side * 85, 45, 7, 38, 10, ink);
      block(x + side * 49, 93, 7, 48, 6, steel);
      block(x + side * 49, 96, 7, 43, 2, '#995b43');
    }
    for (let j = 0; j < 4; j++) {
      const dx = x - 108 + j * 60;
      block(dx, 67, 9, 21, 32, '#2c2b35');
      block(dx, 61, 10, 20, 5, '#cf5927');
      block(dx, 67, 11, 1, 32, steel);
      for (const side of [-1, 1]) {
        block(dx + side * 5, 73, 11, 6, 12, '#ffbd70');
        const win = dx + 29 + side * 8;
        block(win, 73, 9, 16, 16, steel);
        block(win, 73, 10, 14, 13, random() > .3 ? '#ffcf82' : '#eaa15f');
        block(win, 78, 11, 14, 2, '#ffe6b2');
        if (random() > .4) {
          block(win, 68, 12, 6, 4, '#764045');
          block(win, 71, 12, 3.5, 4, '#764045');
        }
      }
    }
    if (car % 2 === 0) {
      beam(x, 90, x + 22, 105, 7, 2.5, steel);
      beam(x + 22, 105, x - 9, 122, 7, 2, steel);
      block(x - 9, 122, 7, 19, 2, steel);
    }
  }
  const train = layer(0);

  // Nearer utility poles frame the moving cars.
  for (let x = -1150; x < 1250; x += 520) {
    block(x, 118, 0, 8, 236, ink);
    block(x - 3.5, 118, 1, 1, 236, '#7e5041');
    for (const y of [224, 211, 173]) {
      block(x, y, 2, 50, 3, ink);
      for (const dx of [-21, -13, 13, 21]) block(x + dx, y + 4, 2, 3, 7, ink);
      for (let j = 0; j < 16; j++) {
        const sag = n => y + 6 - Math.sin(n * Math.PI/16) * (y === 211 ? 62 : 42);
        beam(x + j * 32.5, sag(j), x + (j + 1) * 32.5, sag(j + 1), 2, y === 173 ? 2.7 : 1.4, ink);
      }
    }
    block(x - 9, 193, 2, 10, 24, ink);
    block(x + 10, 155, 2, 11, 25, ink);
    beam(x, 210, x - 70, 0, 3, 1.6, ink);
  }
  const poles = layer(70);

  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  let playing = !reduced.matches, visible = false, frame, last = 0, distance = 1340;
  let target = 0, offset = 0;
  function draw() {
    // An orthographic camera has no perspective parallax. Move nearby poles
    // farther than distant buildings for the same pointer movement.
    districts.forEach((group, i) => group.position.x = offset * (i + 1) * 2);
    poles.position.x = offset * 22;
    train.position.x = 960 - distance;
    renderer.render(scene, camera);
  }
  function tick(time) {
    if (time - last >= 1000/32) {
      distance = (distance + Math.min(time - last, 80) * .105) % 3200;
      offset += (target - offset) * .06;
      last = time;
      draw();
    }
    frame = requestAnimationFrame(tick);
  }
  function update() {
    cancelAnimationFrame(frame);
    if (playing && visible && !document.hidden) frame = requestAnimationFrame(tick);
    button.querySelector('use').setAttribute('href', playing ? '#pause' : '#play');
    button.setAttribute('aria-label', (playing ? 'Pause' : 'Play') + ' train animation');
  }
  new ResizeObserver(() => {
    const width = canvas.clientWidth, height = canvas.clientHeight;
    renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    renderer.setSize(width, height, false);
    // Keep 320 world units of height visible. Recompute the horizontal span
    // to keep the wheels round when a phone changes orientation.
    camera.right = 160 * width / height;
    camera.left = -camera.right;
    camera.updateProjectionMatrix();
    draw();
  }).observe(canvas);
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; update(); }).observe(canvas);
  document.querySelector('.mast').onpointermove = e => { target = e.clientX / innerWidth - .5; };
  document.addEventListener('visibilitychange', update);
  reduced.addEventListener('change', () => { playing = !reduced.matches; update(); });
  button.onclick = () => { playing = !playing; update(); };
  button.hidden = false;
  update();
})();
