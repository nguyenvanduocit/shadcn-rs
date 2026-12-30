// A canvas and a text field of the page per window. All component hit testing and painting stays in gui.
//
// The browser edits the text field (a textarea), which holds a copy of the text of the focused input, so that Telex,
// corrections, suggestions, dictation and a held delete work on whole words as in any page. What the browser makes of
// it goes to the app as typed (`became`), and the app's own text corrects the copy (`held`).
export function connect(canvas, app, input, onError = console.error, wantsText = () => false) {
  const controller = new AbortController()
  let restoring = false
  const on = (el, name, fn) =>
    el.addEventListener(
      name,
      (e) => {
        if (!restoring) fn(e)
      },
      { signal: controller.signal, passive: false },
    )
  let raf,
    composing = false
  const mirrors = () => !wantsText() && app.mirrors()
  const apple = /Mac|iPhone|iPad/.test(navigator.platform)
  function dispose() {
    if (controller.signal.aborted) return
    controller.abort()
    cancelAnimationFrame(raf)
    if (!restoring) app.free()
  }
  function focus() {
    const target = app.editing() || wantsText() ? input : canvas
    if (document.activeElement !== target) target.focus({ preventScroll: true })
  }
  // The field follows the app's text and lies at its caret, where the browser puts what it suggests.
  function follow() {
    const held = app.held()
    if (held) {
      if (input.value !== held.text) input.value = held.text
      if (input.selectionStart !== held.start || input.selectionEnd !== held.end)
        input.setSelectionRange(held.start, held.end)
      input.setAttribute('autocorrect', held.secret ? 'off' : 'on')
      input.spellcheck = !held.secret
      held.free()
    }
    const [x, y] = app.caret()
    const at = x === undefined ? '' : `translate(${Math.round(x)}px, ${Math.round(y)}px)`
    if (input.style.transform !== at) input.style.transform = at
  }
  // What the on-screen keyboard covers. A page zoomed in by its reader shows less of the canvas for another reason.
  function keyboard() {
    const seen = window.visualViewport
    if (!seen || seen.scale > 1.01) return
    const covered = document.activeElement === input ? canvas.clientHeight - seen.height : 0
    app.keyboard(covered > 80 ? Math.round(covered) : 0)
    // The app keeps its caret in view itself; the browser would push the canvas out of the screen for it.
    if (seen.offsetTop > 0 || window.scrollY > 0) window.scrollTo(0, 0)
  }
  async function frame() {
    try {
      if (app.lost()) {
        restoring = true
        try {
          await app.recover()
        } finally {
          restoring = false
        }
        if (controller.signal.aborted) {
          app.free()
          return
        }
      }
      keyboard()
      const scale = window.devicePixelRatio || 1
      app.frame(Math.round(canvas.clientWidth * scale), Math.round(canvas.clientHeight * scale), scale)
      follow()
      const cursor = app.cursor()
      if (canvas.style.cursor !== cursor) canvas.style.cursor = cursor
      if (document.activeElement === canvas || document.activeElement === input) focus()
      raf = requestAnimationFrame(frame)
    } catch (err) {
      controller.abort()
      onError(err)
    }
  }
  // The app has its own context menu, which opens as the button goes down. Apple's mice with one button hold Control.
  const second = (e) => (apple && e.button === 0 && e.ctrlKey ? 2 : e.button)
  let other = false
  on(canvas, 'contextmenu', (e) => e.preventDefault())
  for (const type of ['down', 'move', 'up', 'leave', 'cancel']) {
    on(canvas, 'pointer' + type, (e) => {
      const r = canvas.getBoundingClientRect()
      const x = e.clientX - r.x,
        y = e.clientY - r.y
      if (type === 'down') {
        e.preventDefault()
        canvas.setPointerCapture(e.pointerId)
      }
      if (e.pointerType === 'touch') app.touch(e.pointerId, type, x, y)
      else if (type === 'down' && second(e) > 0) {
        other = true
        app.button(second(e), x, y)
      } else if (type === 'up' && other) other = false
      else if (e.isPrimary) app.pointer(type === 'cancel' ? 'blur' : type, x, y)
      if (type === 'up') {
        follow()
        focus()
      }
    })
  }
  on(window, 'blur', () => app.pointer('blur', 0, 0))
  on(canvas, 'wheel', (e) => {
    e.preventDefault()
    const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? canvas.clientHeight : 1
    app.wheel(e.deltaX * unit, e.deltaY * unit)
  })
  const queries = ['(pointer: coarse)', '(prefers-reduced-motion: reduce)', '(prefers-color-scheme: dark)'].map((q) => matchMedia(q))
  const surroundings = () => app.surroundings(...queries.map((q) => q.matches), document.visibilityState !== 'hidden')
  for (const query of queries) on(query, 'change', surroundings)
  on(document, 'visibilitychange', surroundings)
  surroundings()
  // Files the reader gives the page, read before the app hears of them.
  async function hand(files, tell) {
    try {
      const paths = await app.constructor.take([...files])
      if (!controller.signal.aborted) tell(paths)
    } catch (err) {
      console.error(err)
    }
  }
  const holds = (e) => e.dataTransfer?.types.includes('Files')
  on(window, 'dragover', (e) => {
    if (!holds(e)) return
    e.preventDefault()
    app.hovered(true)
  })
  on(window, 'dragleave', (e) => {
    if (!e.relatedTarget) app.hovered(false)
  })
  on(window, 'drop', (e) => {
    if (!holds(e)) return
    // Or the browser leaves the page for the file.
    e.preventDefault()
    app.hovered(false)
    const r = canvas.getBoundingClientRect()
    hand(e.dataTransfer.files, (paths) => app.dropped(e.clientX - r.x, e.clientY - r.y, paths))
  })
  canvas.tabIndex = 0
  canvas.focus({ preventScroll: true })
  // The app is one program on every system: its shortcuts are Control's, which on Apple's keyboards is Command.
  const main = (e) => (apple ? e.metaKey : e.ctrlKey)
  const extra = (e) => (apple ? e.ctrlKey : e.metaKey)
  const key = (e, name, down) =>
    app.key(name, +e.shiftKey + 2 * main(e) + 4 * e.altKey + 8 * extra(e), !!e.repeat, down)
  // The browser deletes from the copy itself, and moves in it by words: a held key goes on by words, and each system
  // has its own keys for one. Where there is nothing to delete the key is the app's, which may take something else away
  // with it.
  const edits = (e) => {
    if (!mirrors()) return false
    if (e.key === 'Backspace') return input.selectionEnd > 0
    if (e.key === 'Delete') return input.selectionStart < input.value.length
    const far = e.ctrlKey || e.metaKey || e.altKey
    return far && !e.shiftKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')
  }
  // Return is the app's once the browser would begin a line: by then iOS has put the word it corrects in place.
  let shift = false
  const returns = (e) => mirrors() && e.key === 'Enter' && !(e.ctrlKey || e.metaKey || e.altKey)
  for (const el of [canvas, input]) {
    for (const name of ['keydown', 'keyup'])
      on(el, name, (e) => {
        if (e.isComposing || composing || e.key === 'Process' || e.key === 'Dead') return
        if (el === input && edits(e)) return
        if (e.metaKey || e.ctrlKey) {
          // A paste comes as its own event.
          if (main(e) && e.key.toLowerCase() === 'v') return
          // The app's own shortcuts are the app's; the others stay the browser's, but for those that edit.
          const taken = key(e, e.key, name === 'keydown')
          if (taken || (main(e) && ['a', 'c', 'x', 'z', 'y'].includes(e.key.toLowerCase()))) e.preventDefault()
          follow()
          return
        } else if (el === input && [...e.key].length === 1) return
        if (el === input && returns(e)) {
          shift = e.shiftKey && name === 'keydown'
          return
        }
        e.preventDefault()
        key(e, e.key, name === 'keydown')
        follow()
      })
    on(el, 'paste', (e) => {
      e.preventDefault()
      const text = e.clipboardData.getData('text/plain')
      // A copied table is a picture too; its text is what is meant.
      if (!text && e.clipboardData.files.length) return hand(e.clipboardData.files, (paths) => app.paste_files(paths))
      if (wantsText()) for (const char of text) key(e, char, true)
      else app.paste(text)
      follow()
    })
  }
  const enter = () => {
    app.key('Enter', +shift, false, true)
    app.key('Enter', +shift, false, false)
  }
  on(input, 'compositionstart', () => {
    composing = true
  })
  on(input, 'compositionupdate', (e) => {
    if (!wantsText() && !mirrors()) app.preedit(e.data)
  })
  on(input, 'compositionend', (e) => {
    composing = false
    if (mirrors()) return
    if (wantsText()) for (const char of e.data) key(e, char, true)
    else app.commit(e.data)
    input.value = ''
  })
  on(input, 'beforeinput', (e) => {
    if (mirrors()) {
      if (e.inputType === 'insertLineBreak' || e.inputType === 'insertParagraph') {
        e.preventDefault()
        enter()
        follow()
      } else if (e.inputType === 'historyUndo' || e.inputType === 'historyRedo') e.preventDefault()
      return
    }
    if (e.isComposing || composing) return
    e.preventDefault()
    if (e.inputType === 'deleteContentBackward') key(e, 'Backspace', true)
    else if (e.inputType === 'insertLineBreak') enter()
    else if (e.inputType === 'insertText' && e.data) for (const char of e.data) key(e, char, true)
  })
  on(input, 'input', () => {
    if (!mirrors()) return
    app.became(input.value, input.selectionEnd)
    follow()
  })
  // The caret as the keyboard moves it: a hold on iOS's space bar.
  on(document, 'selectionchange', () => {
    if (document.activeElement === input && mirrors() && !composing)
      app.selected(input.selectionStart, input.selectionEnd)
  })
  window.addEventListener(
    'pagehide',
    (e) => {
      if (!e.persisted) dispose()
    },
    { signal: controller.signal },
  )
  frame()
  return dispose
}
