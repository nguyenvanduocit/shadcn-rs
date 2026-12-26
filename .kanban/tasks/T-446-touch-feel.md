# T-446: TOUCH-FEEL
> On a phone a small control is easy to hit with a finger and shows at once that it is pressed.

- **priority**: high
- **effort**: M

## Criteria
- [x] Scenario: A tap beside a small control
  - Given an icon button of 24 px
  - When a finger taps 10 px beside it
  - Then the button is pressed, and nothing in the layout or the look at rest changed
- [x] Scenario: An action in a pressable row
  - Given a row that is a control and holds an action
  - When a finger taps beside the action
  - Then the action takes the tap within its 44 px, and the row takes the rest
- [x] Scenario: The pressed look
  - Given any control of the shadcn styles
  - When a finger goes down on it
  - Then it looks pressed at once, or after 100 ms in something that scrolls, and the click is not delayed
- [x] Scenario: On a phone
  - Given a small app in the iPhone Simulator
  - When a finger taps beside an icon button, between two small buttons and on a button in a list
  - Then each does what the two rules say, in light and dark

## Notes

- lane: normal
- status: done
- round: 1
- note: The owner asked for both on 2026-12-26. Two commits: the targets (D533), then the look.
- note: On an iPhone 17 Pro Simulator (iOS 26.3), by touches sent from outside the app, in light and dark: 10 pt beside a 24 pt icon button presses it and 20 pt does not; of two 4 pt apart each takes its own side; a 30 pt button in a list takes a tap 6 pt above or below it, shows after about 100 ms, and a pan from it neither shows nor clicks. A real iPhone has not been tried.
- note: Review of the look (Codex, one pass, 2026-12-26), five findings, all fixed, each with a test that failed first: a button's 1 px shift lost the click at its top edge; a control turned off and on lit again for a tap that was over; a tap that was refused lit its control; a page dragged from its edge left the slider under the finger lit; a frame that came late cut the 130 ms short.
- note: Review of the targets (Codex, one pass, 2026-12-26), six findings. Four fixed, each with a test that failed first: an action reached out of its row; a layer that came under the finger left the tap; a turned control reached from the box around it; a second finger left a slid press to click (an older hole). A second tap beside an input selects the word there: meant, and said in D533. A handler that panics on the way down: a test was added and passes, no defect.
