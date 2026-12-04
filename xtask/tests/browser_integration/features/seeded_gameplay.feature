Feature: Start a new puzzle in the browser
  Scenario: Open the New Puzzle screen
    Given the game is open on Home
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    And I take a screenshot
