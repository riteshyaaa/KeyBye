const $ = selector => document.querySelector(selector);
const reduce = matchMedia('(prefers-reduced-motion: reduce)');
const examples = [
  ['Ask your agent', $('#words').textContent],
  ['New email', 'Hi Priya, could you send the revised proposal before our call tomorrow?'],
  ['Team chat', 'Just pushed the fix. Can you check the layout on your phone?']
];
let timer;
for (let i = 0; i < 25; i++) {
  const bar = document.createElement('span');
  bar.style.height = 5 + 22 * Math.abs(Math.sin(i * .69) * Math.sin(i * .21)) + 'px';
  bar.style.animationDelay = -i * .12 + 's';
  $('#wave').append(bar);
}
function play(index) {
  clearInterval(timer);
  const [label, text] = examples[index];
  $('#context').textContent = label;
  const start = performance.now();
  const tick = () => {
    const elapsed = reduce.matches ? 4000 : Math.min(performance.now() - start, 4000);
    $('.demo').classList.toggle('running', elapsed < 4000);
    $('time').textContent = '0:0' + Math.floor(elapsed / 1000);
    $('#words').textContent = text.slice(0, Math.ceil(text.length * elapsed / 4000));
    if (elapsed === 4000) clearInterval(timer);
  };
  timer = setInterval(tick, 45);
  tick();
}
function select(selector, action) {
  const buttons = [...document.querySelectorAll(selector + ' button')];
  buttons.forEach((button, index) => {
    button.setAttribute('aria-pressed', index === 0);
    button.onclick = () => {
      buttons.forEach(other => other.setAttribute('aria-pressed', button === other));
      action(index);
    };
  });
}
select('.switcher', play);
$('#replay').onclick = () => $('.switcher [aria-pressed=true]').click();
play(0);
const phrases = [$('blockquote').textContent, 'कल सुबह मिलते हैं।', 'उद्या सकाळी भेटूया.', 'Nos vemos mañana por la mañana.', 'On se retrouve demain matin.', '明日の朝、会いましょう。'];
select('.samples', index => {
  const quote = $('blockquote');
  quote.lang = $('.samples [aria-pressed=true]').lang || 'en';
  quote.textContent = phrases[index];
  if (!reduce.matches) quote.animate([{opacity:0,transform:'translateY(8px)'},{opacity:1}],{duration:350});
});
const observer = new IntersectionObserver(entries => {
  for (const entry of entries) if (entry.isIntersecting) {
    entry.target.classList.add('in');
    observer.unobserve(entry.target);
  }
});
document.querySelectorAll('.split>div,#languages,.end').forEach(node => observer.observe(node));
$('.release').onclick = () => $('#setup').open = true;

// Layered ridgelines with a seeded silhouette, drawn once per resize.
function landscape() {
  const canvas = $('canvas');
  const w = canvas.clientWidth, h = canvas.clientHeight;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = w * scale;
  canvas.height = h * scale;
  const ctx = canvas.getContext('2d');
  ctx.scale(scale, scale);
  let seed = 409;
  const random = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  const noise = Array.from({length:2048}, random);
  function ridge(x) {
    const i = Math.floor(x);
    return noise[i % 2048] * (1-x+i) + noise[(i+1)%2048] * (x-i);
  }
  const colors = ['#d3e1f0','#b1cbe7','#91b6df','#6998d1','#4377b3','#245289','#123364'];
  colors.forEach((color,n) => {
    const points = [];
    for(let x=0;x<=w;x++) {
      const u = x/w, v = Math.abs(2*u-1);
      const height = .67 + n*.061 - v*(.24-n*.012) + .056*Math.sin(11*u+2*n)
        + [1,2,4,8,16,32,64].reduce((s,k)=>s+(ridge(u*7*k+n*142)-.5)*.14/k**.88,0);
      points.push(h * (w < 800 ? .58 + (height-.44)*.77 : height));
    }
    const fill = ctx.createLinearGradient(0, Math.min(...points), 0, h);
    fill.addColorStop(0,color);
    fill.addColorStop(1,n<5?'#c6dff4':color);
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.moveTo(0,h);
    points.forEach((y,x)=>ctx.lineTo(x,y));
    ctx.lineTo(w,h);
    ctx.fill();
    if(n<3) return;
    for(let x=0;x<w;x+=1+Math.floor(random()*(n-2))) {
      const y=points[x]+3, size=(.15+random()**3)*[0,0,0,9,17,38,95][n];
      ctx.beginPath();
      for(let j=0;j<6;j++){
        const half=size*(.04+.022*j), top=y-size+size*.13*j;
        ctx.moveTo(x,top);
        ctx.lineTo(x-half,top+.35*size);
        ctx.lineTo(x+half,top+.35*size);
      }
      ctx.fill();
    }
  });
  if(w<800) return;
  ctx.strokeStyle='#385780';
  ctx.lineWidth=1.6;
  for(const [u,v,r] of [[.16,.33,10],[.19,.3,7],[.13,.32,5],[.8,.38,8],[.83,.36,5]]){
    const x=u*w,y=v*h;
    ctx.beginPath();
    ctx.moveTo(x-r,y-r*.4);
    ctx.quadraticCurveTo(x,y-2,x,y+3);
    ctx.quadraticCurveTo(x+2,y-2,x+r,y-r*.6);
    ctx.stroke();
  }
}
new ResizeObserver(landscape).observe($('.sky'));
