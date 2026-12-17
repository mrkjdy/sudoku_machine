Feature: Fit the Sudoku board to the viewport

  @browser
  Scenario: Keep the board square as the Game header wraps and unwraps
    Given the New Puzzle screen is open
    When I resize the browser viewport to 1024 by 900
    And I enter the seed "0123456789ABCDEF"
    And I choose Start
    Then the Game screen is shown
    And the square board fits below the single-row header with the number pad beside it
    When I resize the browser viewport to 1512 by 950
    Then the square board fits below the single-row header with the number pad beside it
    And the number pad keys are the size of board cells
    When I resize the browser viewport to 800 by 1100
    Then the square board fits below the single-row header with the number pad below it
    And the number pad keys are the size of board cells
    When I resize the browser viewport to 390 by 844
    Then the square board fits below the single-row header with the number pad below it
    When I resize the browser viewport to 844 by 390
    Then the 366-pixel square board fits beside the Game controls
    When I resize the browser viewport to 320 by 390
    Then the square board fits below the wrapped header with the number pad below it
    When I resize the browser viewport to 560 by 390
    Then the square board fits below the single-row header with the number pad beside it

  @browser
  Scenario: Play on a short landscape board and rotate back to portrait
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    And I resize the browser viewport to 736 by 390
    Then the 366-pixel square board fits beside the Game controls
    When I enable browser touch emulation
    Then the 332-pixel square board fits beside the Game controls
    When I resize the browser viewport to 736 by 300
    Then the 276-pixel square board fits beside the Game controls
    When I tap row 1, column 2
    And I tap 6 on the number pad
    Then row 1, column 2 displays "6"
    When I tap Puzzle info
    Then browser focus stays in Puzzle info on "Close"
    When I tap Close Puzzle info
    Then the Game screen is shown
    When I resize the browser viewport to 390 by 844
    Then the square board fits below the single-row header with the number pad below it
    And row 1, column 2 displays "6"

  @browser
  Scenario: Play in landscape when the toolbar covers part of the game
    Given the game is open on Home
    When I resize the browser viewport to 390 by 844
    And I enable browser touch emulation
    Then the game canvas fills the visible portrait viewport
    When I resize the browser viewport to 784 by 300
    And I simulate a 390-pixel large viewport behind the browser toolbar
    Then the game canvas is centered between the page gutters
    When I choose New Puzzle
    And I enter the seed "test"
    When I swipe up in the right page gutter
    Then the browser scrolls to the bottom of the game canvas
    When I tap Start in New Puzzle
    Then the Game screen is shown
    And the 366-pixel square board fits beside the Game controls
    When I swipe down in the left page gutter
    Then the browser scrolls to the top of the game canvas
    When I resize the browser viewport to 390 by 844
    Then the game canvas fills the visible portrait viewport
    And the square board fits below the single-row header with the number pad below it


  @browser
  Scenario: Read and copy a long seed from Puzzle info on a phone-sized screen
    Given the New Puzzle screen is open
    When I resize the browser viewport to 390 by 844
    And I enter the seed "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    And I choose Start
    Then the square board fits below the single-row header with the number pad below it
    When I click row 1, column 1
    And the browser requires a trusted click for clipboard writes
    And I tap Puzzle info
    Then Puzzle info exposes the rules, metadata, and seed "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    When I drag from Copy seed in Puzzle info
    Then the browser has received 0 clipboard writes
    When I tap Copy seed in Puzzle info
    And the clipboard write completes
    Then the browser receives the seed "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ" and announces "Copied"
    When I tap Close Puzzle info
    Then the Game screen is shown
    And the browser exposes the focused editable cell as "Row 1, column 1, Empty"

  @browser
  Scenario Outline: Copy a seed with a trusted keyboard event in Puzzle info
    Given the New Puzzle screen is open
    When I enter the seed "keyboard-seed"
    And I choose Start
    And I tap Puzzle info
    Then Puzzle info exposes the rules, metadata, and seed "keyboard-seed"
    When the browser requires a trusted key press for clipboard writes
    And I press the key sequence "<navigation>, <activation>"
    And the clipboard write completes
    Then the browser receives the seed "keyboard-seed" and announces "Copied"

    Examples:
      | navigation | activation |
      | Arrow Down | Enter      |
      | Arrow Down | Space      |
      | Tab        | Enter      |

  @browser
  Scenario Outline: Activate the focused HTML Puzzle info button
    Given the New Puzzle screen is open
    When I enter the seed "keyboard-seed"
    And I choose Start
    And I tap Puzzle info
    Then browser focus stays in Puzzle info on "Close"
    When the browser requires a trusted click for clipboard writes
    And I focus the browser dialog button "Copy seed keyboard-seed"
    And I press <activation>
    And the clipboard write completes
    Then the browser receives the seed "keyboard-seed" and announces "Copied"
    And browser and game focus agree on the dialog button "Copy seed keyboard-seed"
    When the browser requires a trusted click for clipboard writes
    And I focus the browser dialog button "Close"
    And I press <activation>
    Then the browser exposes the focused Puzzle info button
    And the browser has received 0 clipboard writes

    Examples:
      | activation |
      | Enter      |
      | Space      |

  @browser
  Scenario: Navigate from the focused HTML Puzzle info button
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    And I click row 1, column 2
    And I tap Puzzle info
    Then browser focus stays in Puzzle info on "Close"
    When I focus the browser dialog button "Close"
    And I press Tab
    Then browser and game focus agree on the dialog button "Copy seed test"
    When I press Shift+Tab
    Then browser and game focus agree on the dialog button "Close"
    When I press Arrow Up
    Then browser and game focus agree on the dialog button "Copy seed test"
    When I press Arrow Down
    Then browser and game focus agree on the dialog button "Close"
    When the browser requires a trusted click for clipboard writes
    And I press the key sequence "Tab, Enter"
    And the clipboard write completes
    Then the browser receives the seed "test" and announces "Copied"
    And browser and game focus agree on the dialog button "Copy seed test"
    When I press Escape
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"

  @browser
  Scenario: Tab and Shift+Tab keep keyboard focus in Puzzle info
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    And I click row 1, column 2
    And I tap Puzzle info
    Then browser focus stays in Puzzle info on "Close"
    When I press Tab
    Then browser focus stays in Puzzle info on "Copy seed test"
    When I press Tab
    Then browser focus stays in Puzzle info on "Close"
    When I press Shift+Tab
    Then browser focus stays in Puzzle info on "Copy seed test"
    When I press Escape
    Then the Game screen is shown
    And the browser exposes the focused editable cell as "Row 1, column 2, Empty"

  @browser
  Scenario: Closing Puzzle info without a selected cell restores browser focus to its opener
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    And I tap Puzzle info
    Then browser focus stays in Puzzle info on "Close"
    When I press Escape
    Then the browser exposes the focused Puzzle info button
    When I press Enter
    Then browser focus stays in Puzzle info on "Close"
    When I tap Close Puzzle info
    Then the browser exposes the focused Puzzle info button
    When I press Arrow Down
    Then the browser exposes the focused read-only cell as "Row 1, column 1, 5, read-only"
