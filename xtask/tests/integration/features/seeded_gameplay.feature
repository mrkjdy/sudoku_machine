Feature: Play a seeded puzzle
  Scenario: Continue a seeded puzzle after returning Home with Escape
    Given the game is open on Home
    When I click the disabled Continue button
    Then the Home screen is shown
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
    And I capture a checkpoint
    When I press Escape
    Then no cell has focus
    And the Game screen is shown
    When I press Escape
    Then the Home screen is shown
    When I choose Continue
    Then the Game screen is shown
    And the seed "test" is displayed
    And row 1, column 2 displays "6"
    When I choose Pause
    Then the Home screen is shown
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 2 is empty
