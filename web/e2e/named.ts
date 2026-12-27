// A button by what names it: the disc is a picture, and its name says what a press does.

/** The name of a button, as a function in a script of the page. */
export const NAMED = `button => (button.ariaLabel ?? button.textContent.trim())`

/** The button with this name, as an expression in a script of the page. */
export const named = (words: string): string => `[...document.querySelectorAll("button")].find(button => (${NAMED})(button) === ${JSON.stringify(words)})`
