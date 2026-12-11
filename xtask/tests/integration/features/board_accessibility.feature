Feature: Expose the Sudoku board to assistive technology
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
