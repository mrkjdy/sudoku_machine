Feature: Play a seeded puzzle in the browser
  Scenario: Enter a digit and return Home with Escape
    Given the game is open on Home
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And the seed "test" is displayed
    And row 1, column 2 is empty
    When I click row 1, column 2
    And I type "6"
    Then row 1, column 2 displays "6"
    And I take a screenshot
    When I press Escape
    Then no cell has focus
    And the Game screen is shown
    When I press Escape
    Then the Home screen is shown
