Feature: Resume puzzles from History after a restart
  Scenario: Resume two attempts with the same seed after restarting
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 1 displays "5"
    When I click row 1, column 2
    And I type "6"
    And the game timer reaches 5 seconds
    Then the playthrough is saved with "6" in row 1, column 2 and at least 5 seconds
    When I choose Pause
    Then the Home screen is shown
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 2 is empty
    When I click row 1, column 2
    And I type "8"
    And the game timer reaches 2 seconds
    Then the playthrough is saved with "8" in row 1, column 2 and at least 2 seconds
    When I choose Pause
    Then the Home screen is shown
    When I close and reopen the game
    Then the two saved attempts for seed "test" have distinct entries and timers
    When I choose History
    Then the History screen is shown
    When I choose History attempt 1
    Then the attempt with 8 in row 1, column 2 is restored
    When I choose Pause
    Then the Home screen is shown
    When I choose History
    Then the History screen is shown
    When I choose History attempt 2
    Then the attempt with 6 in row 1, column 2 is restored

  @browser
  Scenario: Continue a long-seed History card with the keyboard in a narrow window
    Given the New Puzzle screen is open
    When I enter the seed "1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    Then the Home screen is shown
    When I choose History
    Then the History screen is shown
    When I resize the browser viewport to 280 by 600
    Then the browser exposes the visible History action as "Continue Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Arrow Down
    And I press Arrow Down
    Then the browser exposes the focused History action as "Continue Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Enter
    Then the Game screen is shown
