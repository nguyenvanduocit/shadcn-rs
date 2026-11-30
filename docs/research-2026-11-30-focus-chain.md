# Returning focus through a removed menu

The architect owns D135. After a menu item opens a modal, closing the modal should return keyboard focus to the live dropdown trigger. The workload includes overlapping scopes, several removals in one frame, and frames with no scope changes.

The refx behaviour query for FocusScope restore focus leads to Reka's single saved active element in `references/reka-ui/packages/core/src/FocusScope/FocusScope.vue:259-271`. Lines 279–290 check whether focus has left and pass the saved element or body to focus. A removed menu item can still be the saved object. The check in `FocusScope/utils.ts:26-63` preserves focus taken elsewhere. Radix's dropdown-to-dialog story explicitly refocuses the dropdown trigger on dialog close. [Radix story, lines 626–675](https://github.com/radix-ui/primitives/blob/main/apps/storybook/stories/dropdown-menu.stories.tsx#L626-L675)

React Aria walks ancestor scopes until it finds a connected restore target and rewrites restoration links when removing an ancestor. This preserves an invoker across intermediate unmounts. [FocusScope.tsx, lines 834–845](https://github.com/adobe/react-spectrum/blob/main/packages/react-aria/src/focus/FocusScope.tsx#L834-L845) [Removal, lines 1114–1120](https://github.com/adobe/react-spectrum/blob/main/packages/react-aria/src/focus/FocusScope.tsx#L1114-L1120)

Keep the candidate handles in priority order at open time. Resolve them against the current frame and modal floor at close. This follows the APG invoker rule while avoiding a retained scope tree after unmount. Revisit if open-time copying at observed scope depths exceeds the interaction budget. [Dialog keyboard interaction](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/#keyboardinteraction)
