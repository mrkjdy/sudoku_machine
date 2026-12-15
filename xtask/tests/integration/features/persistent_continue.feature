Feature: Continue a saved puzzle after closing the game
  Scenario: Restore the board and timer after closing the game
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 1 displays "5"
    And row 1, column 2 is empty
    When the game timer reaches 3 seconds
    Then the playthrough is saved with "" in row 1, column 2 and at least 3 seconds
    When I close and reopen the game
    And I choose Continue
    Then the Game screen is shown
    And the game timer already shows at least 3 seconds
    When I click row 1, column 2
    And I type "6"
    Then row 1, column 2 displays "6"
    And the playthrough is saved with "6" in row 1, column 2 and at least 3 seconds
    When I close and reopen the game
    Then the Home screen is shown
    When I choose Continue
    Then the Game screen is shown
    And the game timer already shows at least 3 seconds
    And the seed "test" is displayed
    And row 1, column 1 displays "5"
    And row 1, column 2 displays "6"
    When I choose Pause
    Then the Home screen is shown
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And the playthrough is saved with "" in row 1, column 2 and at least 0 seconds
    When I close and reopen the game
    Then storage has two independent playthroughs with the same seed
    When I choose Continue
    Then the Game screen is shown
    And row 1, column 2 is empty

  Scenario: Keep Continue disabled when the save is missing or corrupt
    Given the game is open on Home
    Then Continue is disabled
    When the save is corrupted
    And I close and reopen the game
    Then Continue is disabled
    When I choose New Puzzle
    Then the New Puzzle screen is shown
