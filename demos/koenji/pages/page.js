(() => {
  const $ = id => document.getElementById(id);
  const viewer = $('viewer');
  const stage = $('stage');
  const full = $('full');
  const modes = $('modes');
  const places = [...$('places').children];
  const photos = new Map();
  const slide = stage.querySelector('input');
  const divider = full.querySelector('input');
  const download = document.querySelector('.download');
  if (location.protocol === 'file:' && download) {
    download.hidden = false;
    $('unavailable').hidden = true;
  }

  // Keep both sliders usable at the edges, including when the images are zoomed.
  function setCut(input, value) {
    input.value = Math.max(0, Math.min(100, value));
    const parent = input.parentNode;
    parent.style.setProperty('--cut', input.value + '%');
    parent.querySelector('.left').hidden = input.value < 18;
    parent.querySelector('.right').hidden = input.value > 82;
  }

  for (const input of [slide, divider]) {
    // Native touch sliders measure against the thumb's hit area. Map drags
    // against the whole picture instead, keeping the input for keyboard use.
    const surface = document.createElement('div');
    surface.className = 'drag';
    input.after(surface);
    input.oninput = () => setCut(input, input.value);
    surface.onpointerdown = event => {
      if (event.button !== 0) return;
      event.preventDefault();
      input.focus({preventScroll: true});
      surface.setPointerCapture(event.pointerId);
      drag(event);
    };
    function drag(event) {
      if (!surface.hasPointerCapture(event.pointerId)) return;
      const box = input.parentNode.getBoundingClientRect();
      setCut(input, (event.clientX - box.left) * 100 / box.width);
    }
    surface.onpointermove = drag;
  }

  // A photo ID is shared by the small comparison, the article and the dialog.
  // Keep its preferred partner here so opening a single crop can lead straight
  // to a matched comparison without guessing from the visible caption.
  function register(id, title, alt, match, src = 'media/' + id + '-2400.webp') {
    photos.set(id, {title, alt, match, src});
  }
  const views = {
    start: ['The Kōenji sign hangs above the vending machines in evening light.', 'Trees arch over the flooded tracks beside the Kōenji sign.'],
    seats: ['Evening sun falls across the row of orange seats.', 'Plants grow between the seats under a broken roof.'],
    drinks: ['Two vending machines stand on the platform.', 'Vines grow inside the broken vending machines.'],
    town: ['The evening sun shines over the buildings across the tracks.', 'A large tree blocks the view of the street.'],
    back: ['A long strip of sunlight falls along the platform doors.', 'Trees and puddles fill the far end of the platform.'],
  };
  for (const button of places) {
    const p = button.dataset.place;
    for (const [index, year] of ['2026', '2126'].entries()) {
      const id = p + '-' + year;
      const name = button.textContent + ' · ' + year;
      register(id, name + ' · Bevy', views[p][index], p + '-' + (index ? '2026' : '2126'));
      register(id + '-original', name + ' · Three.js', views[p][index], id);
    }
  }

  // Article links work as full-size links even without JavaScript.
  const icon = name => '<svg aria-hidden="true"><use href="#' + name + '"/></svg>';
  for (const link of document.querySelectorAll('.photo')) {
    const id = link.getAttribute('href').split('/').pop().replace(/(-2400|-1200)?\.webp$/, '');
    const group = link.closest('.gallery');
    const title = link.nextElementSibling.textContent;
    link.dataset.id = id;
    if (!photos.has(id)) {
      register(id, group ? group.dataset.title + ' · ' + title : title,
        link.querySelector('img').alt, link.dataset.match, link.getAttribute('href'));
    }
    link.insertAdjacentHTML('beforeend', icon('expand'));
    link.setAttribute('aria-label', 'Enlarge ' + photos.get(id).title);
    link.setAttribute('aria-haspopup', 'dialog');
    link.onclick = event => {
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      openViewer(id);
    };
  }
  for (const group of document.querySelectorAll('.gallery')) {
    const ids = [...group.querySelectorAll('.photo')].map(link => link.dataset.id);
    ids.forEach((id, i) => photos.get(id).match = ids[i ? 0 : ids.length - 1]);
    const button = document.createElement('button');
    button.className = 'control';
    button.innerHTML = icon('split') + (group.classList.contains('pair') ? 'Compare Three.js and Bevy' : 'Compare images');
    button.setAttribute('aria-haspopup', 'dialog');
    button.onclick = () => openViewer(ids[0], ids.at(-1));
    group.after(button);
  }

  let place = 'start';
  let left, right;
  function label(parent, a, b) {
    parent.querySelector('.left').textContent = a;
    parent.querySelector('.right').textContent = b;
    parent.querySelector('input').setAttribute('aria-label', 'Compare ' + a + ' on the left with ' + b + ' on the right');
  }
  function showView() {
    const mode = modes.value;
    const years = mode === 'years';
    right = mode === 'hole' ? 'hole-2026' : place + '-' + (years ? '2126' : mode);
    left = years ? place + '-2026' : right + '-original';
    function load(img, id) {
      img.srcset = 'media/' + id + '-1200.webp 1200w, ' + photos.get(id).src + ' 2400w';
      img.src = 'media/' + id + '-1200.webp';
      img.alt = photos.get(id).alt;
    }
    load(stage.querySelector('.over'), left);
    load(stage.querySelector('.under'), right);
    label(stage, years ? '2026' : 'Three.js', years ? '2126' : 'Bevy');
    $('current').textContent = photos.get(left).title + ' and ' + photos.get(right).title;
    $('places').hidden = mode === 'hole';
    for (const button of places) button.setAttribute('aria-pressed', button.dataset.place === place);
    if (+slide.value === 0 || +slide.value === 100) setCut(slide, 50);
  }
  modes.onchange = showView;
  for (const button of places) button.onclick = () => {
    place = button.dataset.place;
    if (modes.value === 'hole') modes.value = 'years';
    showView();
  };
  showView();
  $('enlarge').onclick = () => openViewer(left, right, +slide.value);

  const first = $('first'), second = $('second');
  for (const [id, photo] of photos) {
    first.add(new Option(photo.title, id));
    second.add(new Option(photo.title, id));
  }

  let comparing, zoom = 1, x = 0, y = 0;
  const viewport = full.parentNode;
  const mainImage = full.querySelector('.over img');
  const otherImage = full.querySelector('.under');

  function openViewer(id, other, cut = 50) {
    first.value = id;
    comparing = Boolean(other);
    second.value = other || photos.get(id).match;
    viewer.showModal();
    renderViewer(cut);
  }
  function renderViewer(cut = 50) {
    const a = photos.get(first.value), b = photos.get(second.value);
    full.classList.toggle('single', !comparing);
    $('toggle').setAttribute('aria-pressed', comparing);
    second.hidden = !comparing;
    for (const option of second.options) option.disabled = option.value === first.value;
    mainImage.onload = () => transform(1);
    mainImage.src = a.src;
    mainImage.alt = a.alt;
    if (comparing) {
      otherImage.src = b.src;
      otherImage.alt = b.alt;
      // Show only the distinguishing part of matched titles over the pictures.
      const short = (own, other) => {
        const parts = own.split(' · ');
        const distinct = parts.filter(part => !other.split(' · ').includes(part));
        const name = distinct.join(' · ') || own;
        return name.match(/^\d+\.\d+ s/)?.[0] || name;
      };
      label(full, short(a.title, b.title), short(b.title, a.title));
      setCut(divider, cut);
    }
    transform(1);
  }
  function advance(direction) {
    first.selectedIndex = (first.selectedIndex + first.length + direction) % first.length;
    first.onchange();
  }
  first.onchange = () => {
    second.value = photos.get(first.value).match;
    renderViewer();
  };
  second.onchange = () => renderViewer();
  $('toggle').onclick = () => { comparing = !comparing; renderViewer(); };
  $('close').onclick = () => viewer.close();
  $('previous').onclick = () => advance(-1);
  $('next').onclick = () => advance(1);

  function transform(scale, dx = x, dy = y) {
    zoom = Math.min(4, Math.max(1, scale));
    // On a phone, let the picture grow into the space above and below it.
    const ratio = mainImage.naturalWidth / mainImage.naturalHeight || 16 / 9;
    const width = viewport.clientWidth, height = viewport.clientHeight;
    // Fit the complete image first, then zoom both layers by the same amount.
    // Keeping one origin and one pan limit prevents the two years drifting apart.
    const w = Math.min(width, height * ratio) * zoom, h = w / ratio;
    const clamp = (value, room) => Math.sign(value) * Math.min(Math.abs(value), Math.max(0, room / 2));
    x = clamp(dx, w - width);
    y = clamp(dy, h - height);
    full.style.setProperty('--w', w + 'px');
    full.style.setProperty('--h', h + 'px');
    full.style.setProperty('--pan', 'translate(' + x + 'px,' + y + 'px)');
    full.classList.toggle('zoomed', zoom > 1);
    $('fit').textContent = Math.round(zoom * 100) + '%';
    $('in').disabled = zoom >= 4;
    $('out').disabled = zoom <= 1;
    $('instruction').textContent = zoom > 1
      ? (comparing ? 'Drag the image to pan or the handle to compare.' : 'Drag the image to pan.')
      : (comparing ? 'Drag the divider to compare.' : 'Use the arrows to browse images.');
  }
  $('fit').onclick = () => transform(1);
  $('in').onclick = () => transform(zoom + .5);
  $('out').onclick = () => transform(zoom - .5);
  new ResizeObserver(() => transform(zoom)).observe(viewport);
  full.onwheel = event => {
    if (event.ctrlKey) return;
    event.preventDefault();
    const box = full.getBoundingClientRect();
    const scale = Math.max(1, Math.min(4, zoom - Math.sign(event.deltaY) * .25));
    const offset = (point, pan) => pan + (point - pan) * (1 - scale / zoom);
    transform(scale, offset(event.clientX - box.left - box.width/2, x), offset(event.clientY - box.top - box.height/2, y));
  };
  let origin;
  full.onpointerdown = event => {
    if (event.target.matches('.drag') || zoom === 1 || event.button !== 0) return;
    full.setPointerCapture(event.pointerId);
    origin = [event.clientX - x, event.clientY - y];
  };
  full.onpointermove = event => {
    if (full.hasPointerCapture(event.pointerId)) transform(zoom, event.clientX - origin[0], event.clientY - origin[1]);
  };

  document.addEventListener('keydown', event => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.target.closest('select, video, fieldset, summary, pre')) return;
    const key = event.key.toLowerCase();
    const direction = key === 'arrowleft' ? -1 : key === 'arrowright' ? 1 : 0;
    if (viewer.open) {
      if (direction && event.target !== divider) advance(direction);
      else if (key === '=' || key === '+') transform(zoom + .5);
      else if (key === '-') transform(zoom - .5);
      else if (key === '0') transform(1);
      else return;
    } else {
      if (stage.getBoundingClientRect().bottom < 0) return;
      if (direction && event.target !== slide) setCut(slide, +slide.value + direction * 5);
      else if (/^[1-5]$/.test(key)) places[+key - 1].click();
      else if (key === 'o' || key === 'h') {
        const mode = key === 'h' ? 'hole' : '2026';
        modes.value = modes.value === mode ? 'years' : mode;
        showView();
      } else return;
    }
    event.preventDefault();
  });

  // This calculator runs the two equations in glass.wesl. A reader supplies
  // an angle in degrees. The shader gets its cosine from the viewing direction
  // and the surface normal instead. The two presets come from glass.rs.
  const angle = $('angle'), pane = $('pane');
  angle.closest('fieldset').hidden = false;
  function reflect() {
    const cosine = Math.cos(Number(angle.value) * Math.PI / 180);
    const mirror = Number(pane.value);
    const face = mirror + (1 - mirror) * (1 - cosine) ** 5;
    const share = 2 * face / (1 + face);
    $('degrees').value = angle.value + '°';
    angle.setAttribute('aria-valuetext', angle.value + ' degrees from the surface normal');
    $('reflected').value = (share * 100).toFixed(1) + '%';
    $('through').value = ((1 - share) * 100).toFixed(1) + '%';
    document.querySelector('.balance').style.setProperty('--reflection', share * 100 + '%');
  }
  angle.addEventListener('input', reflect);
  pane.addEventListener('change', reflect);
  reflect();

  // One observer can report both films in a single callback. Use each entry's
  // target so scrolling from one chapter to the next pauses the correct film.
  // Reduced motion disables autoplay but leaves the native play buttons usable.
  const films = document.querySelectorAll('video');
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const playback = new IntersectionObserver(entries => {
    for (const {target, intersectionRatio} of entries) {
      if (intersectionRatio < .45) target.pause();
      else if (!reduced.matches) target.play().catch(() => {});
    }
  }, {threshold: .45});
  films.forEach(film => playback.observe(film));
  reduced.addEventListener('change', () => {
    if (reduced.matches) films.forEach(film => film.pause());
  });
})();
