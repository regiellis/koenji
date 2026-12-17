// Three.js r187, bundled locally so this scene also works on file://.
// The bundle exports BoxGeometry, Color, InstancedMesh, ShaderMaterial,
// Object3D, OrthographicCamera, Scene and WebGLRenderer.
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
  // The same clock drives the railway, sky and crossing. Times are seconds.
  const clock = { value: 0 }, halfWidth = { value: 500 };
  const cycle = 17;
  const common = `
    uniform float t, span;
    varying vec2 world;
    varying vec3 paint;

    float hash(vec2 p) {
      vec3 q = fract(p.xyx * vec3(.1031, .1030, .0973));
      q += dot(q, q.yzx + 33.33);
      return fract((q.x + q.y) * q.z);
    }
    float noise(vec2 p) {
      vec2 a = floor(p), b = fract(p);
      b = b*b*(3.-2.*b);
      return mix(mix(hash(a), hash(a+vec2(1,0)), b.x),
                 mix(hash(a+vec2(0,1)), hash(a+1.), b.x), b.y);
    }
    float night() {
      return t >= 11. ? 0. : smoothstep(2.7, 3.95, t);
    }
    vec2 origin() { return vec2(span*.26, 213.); }

    // A ragged front travels from the sky down to the rail bed, like film.wesl.
    // Recede more softly at sunset to bring the moving train back into view.
    float crossing() {
      if (t < 8.7) return -1.;
      if (t > 11. && t < 14.) return 1.;
      vec2 p = world - origin();
      float terrain = length(p / vec2(max(span, 285.), 320.))*.44 + (1.-world.y/320.)*.43;
      float rough = (noise(world*.025 + t*.38)-.5)*.11 + (noise(world*.115 - t*.9)-.5)*.04;
      float age = min((t-8.7)/2.3, (17.-t)/3.);
      return mix(-.17, 1.28, age) - terrain - rough;
    }
    vec3 edge(float d) {
      float glow = exp(-abs(d)*32.) + exp(-abs(d)*170.);
      return vec3(1.,.58,.18)*glow*(t < 14. ? .94 : .36);
    }
  `;
  const sky = `
    float shock(float age, float r) {
      if (age < 0. || age > 1.4) return 0.;
      float x = abs(r - age*380.);
      return (exp(-x*.55) + .26*exp(-x*.07))*exp(-age*2.9);
    }
    vec3 eclipse(vec2 p, vec3 c) {
      float r = length(p);
      vec3 fire = vec3(1.,.46,.13);
      c += vec3(.35,.62,.84)*shock(t-3.78, r)*.48;
      float spark = smoothstep(4.,4.39,t)*(1.-smoothstep(4.4,4.79,t));
      float seam = abs(p.y-.12*p.x+(noise(vec2(p.x*.13,t*20.))-.5)*(2.+.18*abs(p.x)));
      c += spark*fire*(exp(-seam*.8)*2.+exp(-seam*.12)) * exp(-abs(p.x)*.016);
      float size = smoothstep(4.38,4.93,t)*(1.-smoothstep(8.,8.23,t));
      if (size > .001) {
        // The far side of the tilted disc curls around the shadow. Threads
        // closer to the rim revolve faster than the cooler outer stream.
        vec2 q = mat2(.986,-.166,.166,.986)*p/(38.*size);
        float d = length(q);
        float a = atan(q.y, q.x);
        float ring = abs(d-1.);
        float orbit = a - t*2.6/max(1., d);
        float textureRing = noise(vec2(d*24., sin(orbit)*5.+t));
        float arc = abs(d-1.1-.08*sin(a));
        float disc = length(vec2(q.x, q.y*6.));
        float strand = noise(vec2(disc*13., sin(atan(q.y*6.,q.x)-t*3.)*3.));
        float heat = (.22+.9*strand)*(1.-smoothstep(1.,4.7,disc));
        heat += (.15+.95*textureRing)*exp(-arc*6.);
        heat *= clamp(1.-q.x*.26,.48,1.7);
        c += fire*(.23*exp(-ring*1.4)+.13*exp(-abs(q.y)*3.-abs(q.x)*.6));
        c = mix(vec3(.006,.009,.016), c+fire*heat*1.75, smoothstep(.96,1.02,d));
        c += vec3(1.,.82,.54)*(exp(-ring*39.)*1.6 + .65*heat*heat*smoothstep(.94,1.,d));
        c += vec3(1.,.72,.39)*exp(-abs(q.y+.085)*18.-abs(q.x)*.44)*.78;
      }
      float flash = shock(t-4.42,r)+shock(t-8.19,r);
      return c + fire*flash + vec3(1.,.79,.53)*exp(-r*.024-abs(t-8.2)*11.);
    }
    vec3 evening() {
      float y = world.y;
      vec3 c = mix(vec3(1.,.70,.38),vec3(.76,.46,.38),smoothstep(103.,169.,y));
      c = mix(c,vec3(.33,.27,.33),smoothstep(159.,239.,y));
      c = mix(c,vec3(.09,.114,.16),smoothstep(215.,320.,y));
      float sun = distance(world,vec2(.22*span,166.));
      c += vec3(.24,.17,.05)*exp(-sun*.019);
      c = mix(vec3(1.,.97,.81),c,smoothstep(16.,17.,sun));
      if (t <= 2.7 || t >= 11.) return c;
      vec2 p = world - origin();
      vec3 dark = mix(vec3(.02,.04,.092),vec3(.14,.28,.38),exp(-abs(y-117.)*.013));
      vec2 cell = world*.09;
      float star = hash(floor(cell));
      dark += step(.86,star)*pow(star,9.)*exp(-length(fract(cell)-.5)*21.);
      return eclipse(p,mix(c,dark,night()));
    }
    vec3 summer() {
      float h = world.y/320.;
      vec3 c = mix(vec3(1.,.97,.75),vec3(.14,.62,.83),smoothstep(.24,1.,h));
      vec2 at = (world-vec2(t*5.,0.))*vec2(.012,.03);
      float cloud = noise(at)*.7 + noise(at*2.1)*.22 + noise(at*5.)*.08;
      c = mix(c,vec3(1.,1.,.93),smoothstep(.56,.68,cloud)*.83);
      float sun = length(world-vec2(.47*span,236.));
      return c + vec3(.57,.39,.12)*(exp(-sun*.014)+1.-smoothstep(19.,20.,sun));
    }
    void main() {
      float d = crossing();
      vec3 c = d < 0. ? evening() : summer();
      gl_FragColor = vec4(c + edge(d),1.);
    }
  `;
  const railway = `
    uniform float era;
    void main() {
      float d = crossing();
      if ((era > 0. && d < 0.) || (era < 0. && d >= 0.)) discard;
      vec3 c = paint;
      if (d >= 0.) {
        if (era == 0.) c = mix(vec3(.045,.14,.15),vec3(.69,.85,.72),c.r);
      } else {
        float dark = night();
        if (c.r > .7 && t < 11.) dark = smoothstep(3.2,3.45,t + world.x*.00075);
        c = mix(c, vec3(.025,.045,.09) + c.r*vec3(.065,.11,.16), dark);
      }
      gl_FragColor = vec4(c + edge(d),1.);
    }
  `;
  function surface(fragment, era = 0) {
    return new THREE.ShaderMaterial({
      uniforms: { t: clock, span: halfWidth, era: { value: era } },
      vertexShader: `
        uniform float t, era;
        varying vec2 world;
        varying vec3 paint;
        void main() {
          vec4 p = modelMatrix * instanceMatrix * vec4(position,1.);
          if (era > 0.) {
            vec2 center = instanceMatrix[3].xy;
            p.x += sin(t*2.+center.y*.023+center.x*.014)*center.y*.009;
          }
          world = p.xy;
          paint = instanceColor;
          gl_Position = projectionMatrix * viewMatrix * p;
        }
      `,
      fragmentShader: common + fragment
    });
  }
  const material = surface(railway);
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
  function layer(z, paint = material) {
    const group = new THREE.InstancedMesh(geometry, paint, parts.length);
    parts.forEach(([matrix, color], i) => {
      group.setMatrixAt(i, matrix);
      group.setColorAt(i, new THREE.Color(color).convertLinearToSRGB());
    });
    group.position.z = z;
    scene.add(group);
    parts = [];
    return group;
  }

  block(0, 160, 0, 3000, 320, '#ffffff');
  layer(-270, surface(sky));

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
  const train = layer(0, surface(railway, -1));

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

  // In 2126 the wires survive, but trees have rooted in the empty viaduct.
  // Generate the canopy once. Only the breeze and falling leaves move.
  const summer = surface(railway, 1);
  function tree(x, base, h, scale) {
    const bark = '#243c32';
    const lean = (random()-.5)*h*.47;
    beam(x,base,x+lean*.35,base+h*.58,0,h*.064,bark);
    for (let i=0; i<7; i++) {
      const side = i/3-1;
      const x1 = x + lean + side*h*.43;
      const y1 = base + h*(.96 - side*side*.28 - random()*.14);
      beam(x+lean*.26,base+h*.46,x1,y1,0,h*.026,bark);
      const radius = h*(.105+random()*.1)*scale;
      for (let j=0; j<32; j++) {
        const dx = (random()*2-1)*radius;
        const dy = (random()*2-1)*Math.sqrt(radius*radius-dx*dx)*.74;
        const lit = dy/radius+dx/radius*.21+random()*.45;
        const color = lit < -.13 ? '#123e37' : lit < .3 ? '#216146' :
          lit < .64 ? '#498649' : lit < .91 ? '#8cb84d' : '#c6d968';
        block(x1+dx,y1+dy,1+j*.12, radius*(.23+random()*.67),radius*.35,color,(random()-.5)*.8);
      }
    }
  }
  for (let x=-1150; x<1250; x+=60+random()*88) tree(x,35,60+random()*80,1.45);
  const grove = layer(-75, summer);
  for (let x=-1100; x<1250; x+=200+random()*130) tree(x,37,96+random()*111,1.);
  for (let x=-1200; x<1250; x+=4) {
    const y = 43+random()*8+5*Math.sin(x*.08);
    block(x,38,7,6,2*(y-38),'#174638');
    block(x,y,8,6,5+random()*8,random()>.4 ? '#76a43c' : '#adc955',random()-.5);
    if (random()<.36) block(x,31,9,3,random()*42,'#42783e');
  }
  const canopy = layer(30, summer);
  for (let i=0; i<160; i++) {
    block(random()*2400-1200,random()*265,0,2+random()*4,2,
      random()>.4 ? '#f3de83' : '#80ab42',random()*3);
  }
  const leaves = layer(85, summer);

  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  let playing = !reduced.matches, visible = false, frame, last = 0;
  let target = 0, offset = 0;
  function draw() {
    // An orthographic camera has no perspective parallax. Move nearby poles
    // farther than distant buildings for the same pointer movement.
    districts.forEach((group, i) => group.position.x = offset * (i + 1) * 2);
    poles.position.x = offset * 22;
    // Reset while hidden by summer. Integrate a linear deceleration so the
    // train crosses the loop boundary at exactly the same speed and position.
    const t = clock.value, travel = t >= 14 ? t - cycle : t;
    const braking = Math.max(0, Math.min(1.6, travel-2));
    train.position.x = -380 - 105*(Math.min(2,travel)+braking*(1-braking/3.2));
    grove.visible = canopy.visible = leaves.visible = t >= 8.7;
    train.visible = t < 11 || t >= 14;
    leaves.position.set((t-10)*15, (10-t)*8, 85);
    renderer.render(scene, camera);
  }
  function tick(time) {
    if (time - last >= 1000/32) {
      clock.value = (clock.value + Math.min(time - last, 80)/1000) % cycle;
      offset += (target - offset) * .06;
      last = time;
      draw();
    }
    frame = requestAnimationFrame(tick);
  }
  function update() {
    cancelAnimationFrame(frame);
    last = performance.now();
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
    halfWidth.value = camera.right;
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
