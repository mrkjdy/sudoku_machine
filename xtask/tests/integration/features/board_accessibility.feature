Feature: Expose the Sudoku board to assistive technology
  @browser
  Scenario Outline: Enter, replace, and erase a digit using touch in <orientation>
    Given the New Puzzle screen is open
    When I resize the browser viewport to <width> by <height>
    And I enter the seed "test"
    And I choose Start
    And I enable browser touch emulation
    Then the Game screen is shown
    And the browser exposes all number pad buttons as disabled
    When I tap 6 on the number pad
    And I tap backspace on the number pad
    Then the browser exposes the Sudoku grid with no active cell
    And row 1, column 2 is empty
    When I tap row 1, column 1
    Then the browser exposes the focused read-only cell as "Row 1, column 1, 5, read-only"
    And the browser exposes all number pad buttons as disabled
    When I tap 6 on the number pad
    And I tap backspace on the number pad
    Then row 1, column 1 displays "5"
    When I tap row 1, column 2
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    And the browser exposes all number pad buttons as enabled
    When I tap 6 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, 6"
    When I tap 9 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, 9"
    When I tap backspace on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    When I activate 4 from the accessible number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, 4"
    When I activate Erase cell from the accessible number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    When I press Arrow Right
    Then the browser exposes the focused editable cell as "Row 1, column 3, Empty"
    When I type "8"
    Then the browser exposes the focused editable cell as "Row 1, column 3, 8"
    When I press Delete
    Then the browser exposes the focused editable cell as "Row 1, column 3, Empty"

    Examples:
      | orientation | width | height |
      | portrait    | 390   | 844    |
      | landscape   | 844   | 390    |

  @browser
  Scenario: Mark, restore, and erase candidates with touch and keyboard
    Given the New Puzzle screen is open
    When I resize the browser viewport to 320 by 568
    And I enter the seed "test"
    And I choose Start
    And I enable browser touch emulation
    Then the browser exposes the Mark candidates toggle as released
    When I tap the number pad mode toggle
    Then the browser exposes the Mark candidates toggle as pressed
    When I tap row 1, column 1
    And I tap 2 on the number pad
    Then the browser exposes the focused read-only cell as "Row 1, column 1, 5, read-only"
    When I tap row 1, column 2
    And I tap 2 on the number pad
    And I type "6"
    And I tap 9 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Candidates 2, 6, 9"
    And row 1, column 2 is empty
    When I resize the browser viewport to 568 by 320
    Then the 244-pixel square board fits beside the Game controls
    And the browser exposes the focused editable cell as "Row 1, column 2, Candidates 2, 6, 9"
    When I tap 6 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Candidates 2, 9"
    When I choose Pause
    Then the Home screen is shown
    When I close and reopen the game
    And I choose Continue
    Then the browser exposes the Mark candidates toggle as released
    When I tap row 1, column 2
    Then the browser exposes the focused editable cell as "Row 1, column 2, Candidates 2, 9"
    When I tap backspace on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    And the browser exposes the Mark candidates toggle as released
    When I tap row 1, column 3
    And I tap 6 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 3, 6"
    When I activate Mark candidates from the accessible number pad
    And I activate Erase cell from the accessible number pad
    Then the browser exposes the Mark candidates toggle as pressed
    And the browser exposes the focused editable cell as "Row 1, column 3, Empty"
    When I press Space
    And I tap 6 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 3, 6"
    When I press Space
    Then the browser exposes the Mark candidates toggle as pressed
    When I tap 7 on the number pad
    And I tap 9 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 3, Candidates 7, 9"
    When I press Backspace
    Then the browser exposes the focused editable cell as "Row 1, column 3, Empty"
    And the browser exposes the Mark candidates toggle as pressed
    When I press Space
    And I type "6"
    Then the browser exposes the focused editable cell as "Row 1, column 3, 6"
    When I press Space
    And I press Delete
    Then the browser exposes the focused editable cell as "Row 1, column 3, Empty"
    And the browser exposes the Mark candidates toggle as pressed
    When I choose Pause
    Then the Home screen is shown
    When I close and reopen the game
    And I choose Continue
    Then the Game screen is shown
    When I tap row 1, column 2
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    When I tap row 1, column 3
    Then the browser exposes the focused editable cell as "Row 1, column 3, Empty"

  @browser
  Scenario: Navigate and edit the accessible Sudoku grid
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And the browser exposes a 9 by 9 Sudoku grid
    When I press Arrow Down
    Then the browser exposes the focused read-only cell as "Row 1, column 1, 5, read-only"
    When I press Arrow Right
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    When I type "6"
    Then the browser exposes the focused editable cell as "Row 1, column 2, 6"
    When I press Delete
    Then the browser exposes the focused editable cell as "Row 1, column 2, Empty"
    When I press Escape
    Then the browser exposes the Sudoku grid with no active cell
    And the Game screen is shown
    When I press Escape
    Then the Home screen is shown
    And the browser no longer exposes the Sudoku grid

  @browser
  Scenario: Rebuild the accessible Sudoku grid when continuing
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    When I click row 1, column 2
    And I type "6"
    And I choose Pause
    Then the Home screen is shown
    And the browser no longer exposes the Sudoku grid
    When I choose Continue
    Then the Game screen is shown
    And row 1, column 2 displays "6"
    And the browser exposes the Sudoku grid with no active cell
    When I press Arrow Down
    And I press Arrow Right
    Then the browser exposes the focused editable cell as "Row 1, column 2, 6"
