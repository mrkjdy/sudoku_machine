Feature: Fit the Sudoku board to the viewport

  @browser
  Scenario: Keep the board square as the Game header wraps and unwraps
    Given the New Puzzle screen is open
    When I resize the browser viewport to 1024 by 900
    And I enter the seed "0123456789ABCDEF"
    And I choose Start
    Then the Game screen is shown
    And the square board fills the available space below the single-row header
    When I resize the browser viewport to 390 by 844
    Then the square board fills the available space below the wrapped header
    When I resize the browser viewport to 844 by 390
    Then the square board fills the available space below the single-row header
    When I resize the browser viewport to 460 by 390
    Then the square board fills the available space below the wrapped header
    When I resize the browser viewport to 560 by 390
    Then the square board fills the available space below the single-row header
