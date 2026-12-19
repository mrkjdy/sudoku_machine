Feature: Edit the seed on the New Puzzle screen
  @browser
  Scenario: Keep editing after a rejected paste
    Given the New Puzzle screen is open
    And I have entered the seed "example-seed"
    And the browser rejects clipboard reads
    When I press Paste
    Then the browser attempted to read the clipboard once
    And the seed field displays "example-seed"
    When I type "x"
    Then the seed field displays "example-seedx"

  @browser
  Scenario: Place the Seed caret only on a tap
    Given the game is opened on a phone viewport of 390 by 844
    When I choose New Puzzle
    And I tap Seed in New Puzzle
    Then the browser and game keep focus on Seed
    When I type "example-seed"
    Then the seed field displays "example-seed"
    When I tap at the start of the Seed text
    Then the Seed touch places the caret and prevents the browser default
    When I type "x"
    Then the seed field displays "xexample-seed"
    When I drag away from and back to the start of the Seed text
    Then the Seed touch leaves caret placement to the browser
    When I hold at the start of the Seed text
    Then the Seed touch leaves caret placement to the browser

  Scenario: Start a puzzle with a pasted seed edit
    Given the New Puzzle screen is open
    And I have entered the seed "example-seed"
    And the clipboard contains "-pasted"
    When I press Paste
    Then the seed field displays "example-seed-pasted"
    When I type "x"
    Then the seed field displays "example-seed-pastedx"
    When I choose Start
    Then the Game screen is shown
    And the seed "example-seed-pastedx" is displayed
