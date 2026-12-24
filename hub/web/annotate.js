import { byId } from './hub.js'

// Claude does not see more detail than this.
const MAX_SIDE = 2_000
const MIN_CROP = 20
const COLOR = '#ff2d2d'
const dialog = byId('annotate')
const canvas = byId('annotate-canvas')
const context = canvas.getContext('2d')
const undo = byId('annotate-undo')

let picture
/** Lines and crops, in the pixels of `picture`. */
let steps = []
let drawing

function shownArea() {
  return steps.findLast(step => step.crop)?.crop ?? { x: 0, y: 0, width: picture.width, height: picture.height }
}

function render() {
  const area = shownArea()
  canvas.width = area.width
  canvas.height = area.height
  context.translate(-area.x, -area.y)
  context.drawImage(picture, 0, 0)
  Object.assign(context, { strokeStyle: COLOR, lineWidth: Math.max(picture.width, picture.height) / 150, lineCap: 'round', lineJoin: 'round' })
  for (const { line } of drawing?.line ? [...steps, drawing] : steps) {
    if (!line) continue
    context.beginPath()
    line.forEach(([x, y]) => context.lineTo(x, y))
    // So that a tap leaves a dot.
    context.lineTo(line.at(-1)[0] + 0.1, line.at(-1)[1])
    context.stroke()
  }
  if (drawing?.from) {
    const { x, y, width, height } = cropOf(drawing)
    context.setLineDash([context.lineWidth * 2])
    context.strokeRect(x, y, width, height)
  }
  undo.disabled = !steps.length
}

function cropOf({ from, to }) {
  const [x, y] = [0, 1].map(axis => Math.round(Math.min(from[axis], to[axis])))
  return { x, y, width: Math.round(Math.abs(from[0] - to[0])), height: Math.round(Math.abs(from[1] - to[1])) }
}

/** Where the finger is, inside the part being shown. */
function pointOf({ clientX, clientY }) {
  const box = canvas.getBoundingClientRect()
  const area = shownArea()
  const inside = (value, size) => Math.min(Math.max(value, 0), 1) * size
  return [area.x + inside((clientX - box.left) / box.width, area.width), area.y + inside((clientY - box.top) / box.height, area.height)]
}

canvas.onpointerdown = event => {
  if (drawing || !picture) return
  canvas.setPointerCapture(event.pointerId)
  const point = pointOf(event)
  drawing = dialog.querySelector('[name=tool]:checked').value === 'crop' ? { from: point, to: point } : { line: [point] }
  render()
}
canvas.onpointermove = event => {
  if (!drawing) return
  if (drawing.line) drawing.line.push(pointOf(event))
  else drawing.to = pointOf(event)
  render()
}
canvas.onpointerup = () => {
  if (!drawing) return
  if (drawing.line) steps.push(drawing)
  else {
    const crop = cropOf(drawing)
    if (crop.width >= MIN_CROP && crop.height >= MIN_CROP) steps.push({ crop })
  }
  drawing = undefined
  render()
}
canvas.onpointercancel = () => {
  drawing = undefined
  render()
}
undo.onclick = () => {
  steps.pop()
  render()
}

/** Lets the user crop and draw on an image. Returns the new one, or nothing if it stays as it was. */
export async function annotate(file) {
  const whole = await createImageBitmap(file)
  const scale = Math.min(1, MAX_SIDE / Math.max(whole.width, whole.height))
  picture = await createImageBitmap(whole, { resizeWidth: Math.max(1, Math.round(whole.width * scale)), resizeHeight: Math.max(1, Math.round(whole.height * scale)), resizeQuality: 'high' })
  steps = []
  drawing = undefined
  render()
  dialog.returnValue = ''
  dialog.showModal()
  await new Promise(resolve => { dialog.addEventListener('close', resolve, { once: true }) })
  if (dialog.returnValue !== 'yes' || !steps.length) return
  const type = file.type === 'image/png' ? 'image/png' : 'image/jpeg'
  const blob = await new Promise(resolve => { canvas.toBlob(resolve, type, 0.9) })
  return new File([blob], file.name.replace(/(\.\w+)?$/, type === 'image/png' ? '.png' : '.jpg'), { type })
}
