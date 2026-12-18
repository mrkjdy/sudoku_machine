Feature: Play Classic Sudoku in a mobile browser

  @browser
  Scenario: Start Classic Sudoku and mark a candidate in a mobile browser
    Given the game is opened on a phone viewport of 390 by 844
    Then the page uses the phone viewport of 390 by 844
    And the Home controls fit on screen
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    And the New Puzzle controls fit on screen
    And Seed is fully visible in the New Puzzle form
    And Start is fully visible in the New Puzzle form
    When I enter the seed "test"
    Then the seed field displays "test"
    When I tap Start in New Puzzle
    Then the Game screen is shown
    And the square board fits below the single-row header with the number pad below it
    When I tap the number pad mode toggle
    Then the browser exposes the Mark candidates toggle as pressed
    When I tap row 1, column 2
    And I tap 2 on the number pad
    Then the browser exposes the focused editable cell as "Row 1, column 2, Candidates 2"
    And row 1, column 2 is empty
